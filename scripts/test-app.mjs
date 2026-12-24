// Tests the real app with real files and programs, in a temporary data folder.
//   Windows: node scripts/test-app.mjs        after: npx tauri build --debug --no-bundle
//   Linux:   scripts/linux.sh app             after: scripts/linux.sh build
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const windows = process.platform === "win32";
// "release" tests what the installer contains.
const build = process.argv[2] === "release" ? "release" : "debug";
const program = resolve(`src-tauri/target/${build}/claude-remote-workstation${windows ? ".exe" : ""}`);
const dir = mkdtempSync(join(tmpdir(), "workstation test & "));
const data = join(dir, "data");
const file = join(data, "workstation.json");
const pictures = resolve("test-output");
mkdirSync(pictures, { recursive: true });
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
async function until(what, check, limit = 15000) {
  const end = Date.now() + limit;
  while (Date.now() < end) {
    try {
      const value = await check();
      if (value) return value;
    } catch {}
    await sleep(80);
  }
  throw new Error(`Timed out: ${what}`);
}
const saved = () => JSON.parse(readFileSync(file, "utf8"));
const passed = (text) => console.log(`ok  ${text}`);
// A stand-in application: writes down exactly what it was given.
const recorder = join(dir, "record.mjs");
writeFileSync(recorder, `import{writeFileSync}from"node:fs";writeFileSync(process.argv[2],JSON.stringify(process.argv.slice(3)))`);
const received = (name) => until(`${name} to start`, () => JSON.parse(readFileSync(join(dir, name), "utf8")));

let app;
function open(extra = {}) {
  app = spawn(program, { env: { ...process.env, WORKSTATION_DATA_DIR: data, ...extra }, stdio: "ignore" });
  app.closed = new Promise((done) => app.once("exit", done));
}

async function onWindows() {
  const port = 9300 + (process.pid % 500);
  let page;
  const start = async () => {
    open({ WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`, WEBVIEW2_USER_DATA_FOLDER: join(dir, "webview") });
    const target = await until("the window", async () => (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page" && t.url.includes("tauri")));
    const socket = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((done) => (socket.onopen = done));
    let last = 0;
    const waiting = new Map();
    socket.onmessage = ({ data: text }) => { const message = JSON.parse(text); waiting.get(message.id)?.(message); };
    const send = (method, params = {}) => new Promise((done) => { waiting.set(++last, done); socket.send(JSON.stringify({ id: last, method, params })); });
    const run = async (code) => {
      const { result } = await send("Runtime.evaluate", { expression: `(async()=>{${code}})()`, awaitPromise: true, returnByValue: true });
      if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description);
      return result.result.value;
    };
    const key = async (key, code, text, modifiers = 0) => {
      await send("Input.dispatchKeyEvent", { type: "keyDown", key, code, text, modifiers, windowsVirtualKeyCode: { Tab: 9, Enter: 13, Escape: 27 }[key] ?? key.toUpperCase().charCodeAt(0) });
      await send("Input.dispatchKeyEvent", { type: "keyUp", key, code, modifiers });
    };
    page = {
      run, key, send,
      type: (text) => send("Input.insertText", { text }),
      click: (name) => until(`button ${name}`, () => run(`const b=[...document.querySelectorAll('dialog[open] button, button')].find(b=>(b.getAttribute('aria-label')??b.textContent).trim()===${JSON.stringify(name)}&&!b.disabled);b?.click();return Boolean(b)`)),
      fill: async (label, text) => {
        await run(`const l=[...document.querySelectorAll('dialog[open] label, main label')].find(l=>l.textContent.startsWith(${JSON.stringify(label)}));const e=document.getElementById(l.htmlFor);e.focus();e.select?.()`);
        await send("Input.insertText", { text });
      },
      choose: (label, text) => run(`const l=[...document.querySelectorAll('dialog[open] label')].find(l=>l.textContent===${JSON.stringify(label)});const s=document.getElementById(l.htmlFor);s.value=[...s.options].find(o=>o.text===${JSON.stringify(text)}).value;s.dispatchEvent(new Event('change',{bubbles:true}))`),
      sees: (text) => until(`text "${text}"`, () => run(`return document.body.innerText.includes(${JSON.stringify(text)})`)),
      picture: async (name) => writeFileSync(join(pictures, `windows-${name}.png`), Buffer.from((await send("Page.captureScreenshot")).result.data, "base64")),
    };
    await until("the devices", () => run("return document.querySelectorAll('.device').length>0"));
  };
  // Asks the window to close, as its close button does.
  const close = async () => {
    execFileSync("taskkill", ["/PID", String(app.pid)], { stdio: "ignore" });
    await Promise.race([app.closed, sleep(5000).then(() => { throw new Error("The window didn't close"); })]);
  };

  await start();
  assert.equal(await page.run("return document.documentElement.dataset.surface"), "glass");
  assert.equal(saved().settings.thisDeviceId, "main-pc");
  passed("starts with the three starter devices and saves them");

  const server = createServer().listen(0, "127.0.0.1");
  await until("the test port", () => server.address());
  const port22 = String(server.address().port);
  await page.click("Add an address for Lubuntu Chromebook");
  await page.fill("Address", "127.0.0.1");
  await page.fill("Port to check", port22);
  await page.click("Save changes");
  await page.click("Check Lubuntu Chromebook");
  await page.sees("Reachable at");
  server.close();
  await page.click("Check Lubuntu Chromebook");
  await page.sees(`On, but port ${port22} is closed`);
  passed("a connection check tells an open port from a closed one");

  await page.click("Apps");
  const add = async (name, path, options) => {
    await page.click("Add shortcut");
    await page.fill("Name", name);
    await page.fill("Program", path);
    await page.fill("Options", options.join("\n"));
    await page.choose("Device", "Lubuntu Chromebook");
    await page.run("document.querySelector('dialog form').requestSubmit()");
    await until("the dialog to close", () => page.run("return !document.querySelector('dialog')"));
  };
  await add("Recorder", process.execPath, [recorder, join(dir, "shortcut.json"), "ssh://{host}", "two words & more"]);
  await page.click("Open Recorder");
  assert.deepEqual(await received("shortcut.json"), ["ssh://127.0.0.1", "two words & more"]);
  await add("Nowhere", "not-installed-here", []);
  await page.sees("Not found on this computer");
  await page.click("Open Nowhere");
  await page.sees("Couldn't find not-installed-here");
  passed("shortcuts start a real program with exact options, and a missing one is explained");
  const names = ["mstsc", "wt", "explorer", "code"];
  const found = await page.run(`return window.__TAURI_INTERNALS__.invoke("programs_found",{programs:${JSON.stringify(names)}})`);
  console.log(`    found here: ${names.filter((_, i) => found[i]).join(", ")}`);
  await page.picture("apps");

  // "code" is a script on Windows, so the editor here is one too.
  const editor = join(dir, "editor.cmd");
  writeFileSync(editor, `@"${process.execPath}" "${recorder}" "${join(dir, "editor.json")}" %*\r\n`);
  const folder = join(dir, "my project & notes");
  mkdirSync(folder);
  await page.click("Settings");
  await page.fill("Editor for project folders", editor);
  await page.click("Projects");
  await page.click("Add project");
  await page.fill("Name", "Test project");
  await page.fill("Folder", folder);
  await page.run("document.querySelector('dialog form').requestSubmit()");
  await page.click("Open in editor");
  assert.deepEqual(await received("editor.json"), [folder]);
  passed("a project folder with spaces and & opens in the editor");

  await page.run("document.getElementById('notes').focus()");
  await page.type("Typed just before closing");
  await close();
  assert.equal(saved().projects.find((p) => p.name === "Test project").notes, "Typed just before closing");
  passed("closing the window saves the last words typed");

  await start();
  await page.sees("Opened Test project in the editor");
  assert.equal(saved().shortcuts.length, 2);
  passed("everything is still there after a restart");

  await page.key("Tab", "Tab");
  assert.equal(await page.run("return document.activeElement.textContent"), "Devices");
  assert.notEqual(await page.run("return getComputedStyle(document.activeElement).outlineStyle"), "none");
  await page.key("5", "Digit5", undefined, 2);
  await page.sees("Appearance");
  passed("keyboard focus is visible and Ctrl+number changes the page");

  let checked = 0;
  for (const [mode, surface] of [["Light", "Glass"], ["Dark", "Glass"], ["Dark", "Solid"]]) {
    await page.run(`[...document.querySelectorAll('nav.sidebar button')][4].click()`);
    await sleep(60);
    await page.run(`for(const t of [${JSON.stringify(mode)},${JSON.stringify(surface)}])[...document.querySelectorAll('.segmented label')].find(l=>l.textContent===t).click()`);
    for (const [width, height] of [[360, 480], [800, 600], [1024, 600], [1366, 768]]) {
      await page.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
      for (let i = 0; i < 5; i++) {
        await page.run(`[...document.querySelectorAll('nav.sidebar button')][${i}].click()`);
        await sleep(60);
        const wide = await page.run("return [...document.querySelectorAll('main *')].filter(e=>e.getClientRects().length&&e.getBoundingClientRect().right>innerWidth+1).map(e=>e.className||e.tagName)");
        assert.deepEqual(wide, [], `page ${i + 1} is too wide at ${width} x ${height}`);
        checked++;
        if (surface === "Glass" && (width === 1024 || width === 360) && i < 2) await page.picture(`${mode.toLowerCase()}-${width}-${i + 1}`);
      }
    }
  }
  await page.send("Emulation.clearDeviceMetricsOverride");
  passed(`${checked} combinations of page, size and look fit their window`);
  await close();

  writeFileSync(file, readFileSync(file, "utf8").slice(0, 400));
  await start();
  await page.sees("the previous save was restored");
  await page.picture("restored");
  assert.ok(saved().devices.length >= 3);
  passed("a damaged data file is set aside and the backup is restored");
  await close();
}

async function onLinux() {
  const run = (...args) => execFileSync("xdotool", args, { encoding: "utf8" }).trim();
  const key = async (...keys) => { run("key", "--delay", "60", ...keys); await sleep(400); };
  const picture = (name) => execFileSync("import", ["-window", "root", join(pictures, `linux-${name}.png`)]);
  const start = async () => {
    open();
    const id = await until("the window", () => run("search", "--onlyvisible", "--name", "^Claude Remote Workstation$").split("\n")[0]);
    run("windowactivate", "--sync", id);
    await sleep(3000);
  };
  const close = async () => {
    run("key", "alt+F4");
    await Promise.race([app.closed, sleep(5000).then(() => { throw new Error("The window didn't close"); })]);
  };
  await start();
  await until("the first save", () => existsSync(file));
  assert.equal(saved().devices.length, 3);
  assert.equal(saved().settings.thisDeviceId, null);
  picture("devices");
  passed("starts with the three starter devices and saves them");
  await close();
  passed("closes when asked");

  const change = saved();
  change.devices[1].address = "127.0.0.1";
  change.shortcuts.push({ id: "record", name: "Recorder", program: process.execPath, args: [recorder, join(dir, "shortcut.json"), "ssh://{host}", "two words & more"], deviceId: "lubuntu-chromebook" });
  const editor = join(dir, "editor.sh");
  writeFileSync(editor, `#!/bin/sh\nexec "${process.execPath}" "${recorder}" "${join(dir, "editor.json")}" "$@"\n`);
  chmodSync(editor, 0o755);
  change.settings.editor = editor;
  const folder = join(dir, "my project & notes");
  mkdirSync(folder);
  Object.assign(change.projects.find((p) => p.deviceId === "main-pc"), { folder });
  writeFileSync(file, JSON.stringify(change));
  await start();
  // Only keys from here on: five pages in the sidebar, then what is on the page.
  await key("ctrl+3");
  await key(...Array(7).fill("Tab"));
  picture("apps-focus");
  await key("Return");
  assert.deepEqual(await received("shortcut.json"), ["ssh://127.0.0.1", "two words & more"]);
  await until("the activity entry", () => saved().activity.some((a) => a.text === "Opened Recorder"));
  passed("a shortcut opened with the keyboard starts a real program with exact options");

  await key("ctrl+2");
  await key("Tab", "Tab", "Return");
  picture("project");
  await key("ctrl+1");
  await key("slash");
  run("type", "--delay", "40", "fire");
  await sleep(500);
  picture("search");
  passed("keyboard search and page keys ran (see the pictures)");
  await close();

  writeFileSync(file, "{ damaged");
  await start();
  picture("restored");
  assert.equal(saved().shortcuts.length, 1);
  passed("a damaged data file is set aside and the backup is restored");
  const pids = execFileSync("ps", ["-eo", "rss,args"], { encoding: "utf8" }).split("\n").filter((line) => /claude-remote-workstation$|WebKit(Web|Network|GPU)Process/.test(line));
  console.log(`    memory, all processes: ${Math.round(pids.reduce((sum, line) => sum + Number.parseInt(line), 0) / 1024)} MB (shared parts counted more than once)`);
  await close();
}

try {
  await (windows ? onWindows() : onLinux());
  const log = readFileSync(join(data, "workstation.log"), "utf8");
  for (const word of ["127.0.0.1", "Recorder", "notes", "Chromebook", dir]) assert.ok(!log.includes(word), `the log contains ${word}`);
  passed("the log has no names, addresses or folders");
  console.log("All app tests passed.");
} catch (problem) {
  console.error(problem);
  process.exitCode = 1;
} finally {
  if (app?.exitCode === null) app.kill();
  await sleep(500);
  try { rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch { console.log(`Left behind: ${dir}`); }
}
