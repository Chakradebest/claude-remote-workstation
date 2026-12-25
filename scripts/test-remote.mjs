// Connects the real Windows app to a real agent in WSL, over the virtual cable between them.
//   after: npx tauri build --debug --no-bundle, and building the agent for Linux
//   node scripts/test-remote.mjs
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const program = resolve("src-tauri/target/debug/claude-remote-workstation.exe");
const linux = (path) => `/mnt/${path[0].toLowerCase()}${path.slice(2).replaceAll("\\", "/")}`;
const agentFile = linux(resolve("agent/target/x86_64-unknown-linux-musl/release/workstation-agent"));
const dir = mkdtempSync(join(tmpdir(), "remote test "));
const pictures = resolve("test-output");
mkdirSync(pictures, { recursive: true });
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
async function until(what, check, limit = 15000) {
  const end = Date.now() + limit;
  while (Date.now() < end) {
    try { const value = await check(); if (value) return value; } catch {}
    await sleep(100);
  }
  throw new Error(`Timed out: ${what}`);
}
const passed = (text) => console.log(`ok  ${text}`);
const wsl = (script) => execFileSync("wsl", ["-d", "Ubuntu", "--", "bash"], { input: script, encoding: "utf8" }).trim();
const home = "/tmp/workstation-e2e";
const around = `export STATE_DIRECTORY=${home}/state RUNTIME_DIRECTORY=${home}/run HOME=${home}/home SHELL=/bin/bash`;
let agent;
const startAgent = () => {
  agent = spawn("wsl", ["-d", "Ubuntu", "--", "bash", "-c", `${around}; exec ${home}/agent run`], { stdio: "ignore" });
};
const stopAgent = () => { try { wsl(`pkill -9 -f '^${home}/agent run' || true`); } catch {} };
const code = () => wsl(`${around}; (${home}/agent pair > ${home}/window 2>&1 &) ; for i in $(seq 50); do grep -q 'Keep this' ${home}/window && break; sleep 0.1; done; grep 'Pairing code' ${home}/window | tr -dc 0-9`);

const port = 9400 + (process.pid % 400);
let app, page;
async function openApp() {
  app = spawn(program, { stdio: "ignore", env: { ...process.env, WORKSTATION_DATA_DIR: join(dir, "data"), WORKSTATION_VIRTUAL_PORTS: "1", WORKSTATION_TEST_FILE: join(dir, "big file.bin"),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`, WEBVIEW2_USER_DATA_FOLDER: join(dir, "webview") } });
  app.closed = new Promise((done) => app.once("exit", done));
  const target = await until("the window", async () => (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page" && t.url.includes("tauri")));
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((done) => (socket.onopen = done));
  let last = 0;
  const waiting = new Map();
  socket.onmessage = ({ data }) => { const m = JSON.parse(data); waiting.get(m.id)?.(m); };
  const send = (method, params = {}) => new Promise((done) => { waiting.set(++last, done); socket.send(JSON.stringify({ id: last, method, params })); });
  const run = async (js) => {
    const { result } = await send("Runtime.evaluate", { expression: `(async()=>{${js}})()`, awaitPromise: true, returnByValue: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description);
    return result.result.value;
  };
  const text = () => run("return document.body.innerText");
  page = {
    run, send, text,
    type: (words) => send("Input.insertText", { text: words }),
    enter: async () => { for (const type of ["keyDown", "keyUp"]) await send("Input.dispatchKeyEvent", { type, key: "Enter", code: "Enter", text: type === "keyDown" ? "\r" : undefined, windowsVirtualKeyCode: 13 }); },
    click: (name) => until(`button ${name}`, () => run(`const all=[...(document.querySelector('dialog[open]')??document).querySelectorAll('button')];const b=all.find(b=>(b.getAttribute('aria-label')??b.textContent).trim()===${JSON.stringify(name)}&&!b.disabled);b?.click();return Boolean(b)`)),
    tab: (name) => run(`[...document.querySelectorAll('.device-head label')].find(l=>l.textContent===${JSON.stringify(name)}).click()`),
    sees: (words, limit) => until(`text "${words}"`, async () => (await text()).includes(words), limit),
    picture: async (name) => { await sleep(300); writeFileSync(join(pictures, `remote-${name}.png`), Buffer.from((await send("Page.captureScreenshot")).result.data, "base64")); },
  };
  await until("the devices", () => run("return document.querySelectorAll('.device').length>0"));
}
const closeApp = async () => { execFileSync("taskkill", ["/PID", String(app.pid)], { stdio: "ignore" }); await Promise.race([app.closed, sleep(6000).then(() => { throw new Error("The app didn't close"); })]); };
const screen = () => page.run("return [...document.querySelectorAll('.xterm-rows > div')].map(d=>d.textContent).join('\\n')");

try {
  stopAgent();
  wsl(`rm -rf ${home}; mkdir -p ${home}/home/projects; cp '${agentFile}' ${home}/agent; chmod +x ${home}/agent; echo hello > ${home}/home/projects/readme.txt`);
  const bytes = randomBytes(60_000_000);
  const hash = createHash("sha256").update(bytes).digest("hex");
  writeFileSync(join(dir, "big file.bin"), bytes);
  await openApp();
  await page.click("Connect device");
  await page.sees("Looking for devices");
  startAgent();
  await page.sees("Pairing code");
  passed("finds the agent by itself");

  const right = code();
  const enter = async (digits) => { await page.run("const i=document.querySelector('.pairing-code');i.focus();i.select()"); await page.type(digits); await page.run("document.querySelector('dialog form').requestSubmit()"); };
  await enter(right === "111111" ? "222222" : "111111");
  await page.sees("That code isn't right");
  await page.picture("pairing");
  await page.run(`const s=[...document.querySelectorAll('dialog select')].at(-1);s.value='lubuntu-chromebook';s.dispatchEvent(new Event('change',{bubbles:true}))`);
  await enter(right);
  await page.sees("Connected, Ethernet");
  await page.sees("Processor");
  await page.sees("Ubuntu 24.04");
  await page.picture("overview");
  passed("refuses a wrong code, then pairs and shows how the device is doing");
  await until("the hardware", () => JSON.parse(readFileSync(join(dir, "data", "workstation.json"))).devices.find((d) => d.id === "lubuntu-chromebook").hardware.ram);
  assert.ok(!readFileSync(join(dir, "data", "workstation.json"), "utf8").includes("identity"));
  passed("fills in the empty hardware fields");

  await page.tab("Files");
  await page.click("projects");
  await page.sees("readme.txt");
  await page.click("Send files");
  await until("the transfer to start", () => page.run("return document.querySelector('.transfers progress')?.value>1e6"));
  stopAgent();
  await page.sees("Waiting to continue");
  await page.sees("Reconnecting");
  startAgent();
  await page.sees("Sent", 30000);
  assert.ok(wsl(`sha256sum '${home}/home/projects/big file.bin'`).startsWith(hash));
  passed("a 60 MB file arrives unchanged, although the agent was killed on the way");
  await page.click("Send files");
  await page.sees("already has a file with this name");
  await page.click("Replace it");
  await until("it to be replaced", async () => !(await page.text()).includes("already has") && !(await page.text()).includes("57 MB of") && !(await page.run("return document.querySelector('.transfers progress')")));
  await sleep(1500);
  await page.click("Download big file.bin");
  await page.sees("Saved as", 30000);
  assert.equal(createHash("sha256").update(readFileSync(join(dir, "big file (2).bin"))).digest("hex"), hash);
  await page.picture("files");
  passed("asks before replacing, and downloads unchanged");

  await page.tab("Terminal");
  await page.click("Open terminal");
  await until("the prompt", async () => (await screen()).includes("~$"));
  await page.type("echo it-works-$((6*7)); X=kept");
  await page.enter();
  await until("the answer", async () => (await screen()).includes("it-works-42"));
  await page.picture("terminal");
  await page.tab("Files");
  await page.tab("Terminal");
  await until("the same terminal", async () => (await screen()).includes("it-works-42"));
  // The connection breaks, but the agent and its session live on.
  const before = wsl(`pgrep -f '^${home}/agent run'`);
  wsl(`kill -STOP ${before}`);
  await page.sees("Waiting for the connection", 20000);
  wsl(`kill -CONT ${before}`);
  await page.sees("Connected, Ethernet", 20000);
  await until("the terminal again", async () => (await page.text()).includes("Close terminal") && !(await page.text()).includes("Waiting for the connection"), 20000);
  await page.run("document.querySelector('.xterm textarea').focus()");
  await page.type("echo still-$X");
  await page.enter();
  await until("the same session", async () => (await screen()).includes("still-kept"));
  passed("the terminal works, stays open on other pages, and survives a break");

  await page.tab("Connection");
  await page.click("Check connection");
  await page.sees("The encrypted connection works");
  await page.sees("opened a terminal");
  await page.picture("connection");
  for (const width of [360, 800]) {
    await page.send("Emulation.setDeviceMetricsOverride", { width, height: 640, deviceScaleFactor: 1, mobile: false });
    for (const tab of ["Overview", "Files", "Terminal", "Connection"]) {
      await page.tab(tab);
      await sleep(150);
      const wide = await page.run("return [...document.querySelectorAll('main *')].filter(e=>!e.closest('.xterm')&&e.getClientRects().length&&e.getBoundingClientRect().right>innerWidth+1).map(e=>e.className||e.tagName)");
      assert.deepEqual(wide, [], `${tab} is too wide at ${width}`);
      if (width === 360) await page.picture(`small-${tab.toLowerCase()}`);
    }
  }
  await page.send("Emulation.clearDeviceMetricsOverride");
  passed("the check explains the connection, and all four parts fit small windows");

  await closeApp();
  await openApp();
  await page.sees("Connected, Ethernet");
  await page.picture("devices");
  passed("connects again by itself after the app restarts");

  // A device that lost its key, or another one at its address, isn't trusted.
  stopAgent();
  wsl(`mv ${home}/state ${home}/old`);
  startAgent();
  await sleep(6000);
  assert.ok(!(await page.text()).includes("Connected, Ethernet"));
  stopAgent();
  wsl(`rm -rf ${home}/state; mv ${home}/old ${home}/state`);
  startAgent();
  await page.sees("Connected, Ethernet", 25000);
  passed("another device in its place is not trusted");

  await page.click("Open Lubuntu Chromebook");
  await page.tab("Connection");
  await page.click("Remove pairing");
  await page.click("Remove pairing");
  await page.sees("Not paired");
  assert.equal(wsl(`cat ${home}/state/paired.json`), "[]");
  passed("removing the pairing works on both sides");
  const log = readFileSync(join(dir, "data", "workstation.log"), "utf8");
  for (const word of ["big file", "projects", "172.", right]) assert.ok(!log.includes(word), `the log contains ${word}`);
  await closeApp();
  console.log("All remote tests passed.");
} catch (problem) {
  console.error(problem);
  if (page) { console.error(await page.text().catch(() => "")); await page.picture("problem").catch(() => {}); }
  process.exitCode = 1;
} finally {
  if (app?.exitCode === null) app.kill();
  stopAgent();
  agent?.kill();
  try { wsl(`rm -rf ${home}`); } catch {}
  await sleep(500);
  try { rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch { console.log(`Left behind: ${dir}`); }
}
