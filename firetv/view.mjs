// Proof of concept: what can be seen of a Fire TV's screen through Android debugging (ADB),
// without installing anything on it. Needs adb and ffmpeg.
//   node firetv/view.mjs info | shot <file.png> | measure [seconds] | watch
//   FIRETV=192.168.1.20:5555 chooses the device
import { execFile, execFileSync, spawn } from "node:child_process";
import { existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { promisify } from "node:util";

const sdk = join(process.env.LOCALAPPDATA ?? "", "Android/Sdk/platform-tools/adb.exe");
const adb = existsSync(sdk) ? sdk : "adb";
const device = process.env.FIRETV;
const options = { encoding: "buffer", maxBuffer: 64 * 1024 * 1024, timeout: 30000 };
const on = (...words) => (device ? ["-s", device, ...words] : words);
const run = async (...words) => (await promisify(execFile)(adb, on(...words), options)).stdout;
const text = async (command) => (await run("shell", command)).toString().replaceAll("\r", "").trim();
const middle = (numbers) => numbers.toSorted((a, b) => a - b)[Math.floor(numbers.length / 2)];
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

async function info() {
  const get = (name) => text(`getprop ${name}`);
  const result = {
    model: await get("ro.product.model"), android: await get("ro.build.version.release"), api: Number(await get("ro.build.version.sdk")), system: await get("ro.build.version.name"),
    abi: await get("ro.product.cpu.abi"), screen: await text("wm size"), density: await text("wm density"), memory: (await text("cat /proc/meminfo")).split("\n")[0],
    storage: (await text("df /data")).split("\n").at(-1), screenrecord: (await text("ls /system/bin/screenrecord")).endsWith("screenrecord"),
  };
  result.isFirstFireTvStick = result.model === "AFTM";
  return result;
}

async function shot() {
  const png = await run("exec-out", "screencap", "-p");
  if (png.length < 24 || png.readUInt32BE(0) !== 0x89504e47) throw new Error(`No picture came back: ${png.subarray(0, 200)}`);
  return { png, width: png.readUInt32BE(16), height: png.readUInt32BE(20) };
}

/** Screenshots in a row. This is a slide show, and is never called video here. */
async function screenshots(seconds) {
  const times = [];
  const end = performance.now() + seconds * 1000;
  let size;
  while (performance.now() < end) {
    const began = performance.now();
    const { width, height } = await shot();
    size = `${width}x${height}`;
    times.push(performance.now() - began);
  }
  return { count: times.length, size, perSecond: Number((times.length / seconds).toFixed(2)), msEach: Math.round(middle(times)) };
}

const recorder = (seconds, size) => ["exec-out", "screenrecord", "--output-format=h264", "--bit-rate", "4000000", ...(size ? ["--size", size] : []), "--time-limit", String(seconds), "-"];

/** The device's own video encoder, as a stream. Counts frames that really arrive. */
async function video(seconds, size) {
  const child = spawn(adb, on(...recorder(seconds, size)), { stdio: ["ignore", "pipe", "pipe"] });
  const chunks = [], frames = [];
  let tail = Buffer.alloc(0), errors = "";
  child.stderr.on("data", (part) => (errors += part));
  child.stdout.on("data", (part) => {
    chunks.push(part);
    const now = performance.now();
    const data = Buffer.concat([tail, part]);
    // A start code, then a coded picture: type 1, or 5 for one that stands alone.
    for (let i = 0; i + 4 < data.length; i++) {
      if (data[i] === 0 && data[i + 1] === 0 && data[i + 2] === 1 && [1, 5].includes(data[i + 3] & 31) && data[i + 4] & 0x80) frames.push(now);
    }
    tail = data.subarray(Math.max(0, data.length - 4));
  });
  const began = performance.now();
  const closed = new Promise((done) => child.on("close", done));
  // The encoder sends a picture only when something changes, so something has to move.
  await sleep(1500);
  const waits = [];
  const down = [20, 19, 22, 21];
  for (let i = 0; performance.now() - began < (seconds - 1.5) * 1000; i++) {
    const before = frames.length, pressed = performance.now();
    await text(`input keyevent ${down[i % 4]}`);
    const limit = performance.now() + 1500;
    while (frames.length === before && performance.now() < limit) await sleep(5);
    if (frames.length > before) waits.push(frames[before] - pressed);
    await sleep(250);
  }
  await closed;
  const all = Buffer.concat(chunks);
  if (!frames.length) return { works: false, error: (errors || all.subarray(0, 200).toString()).trim() };
  const span = (frames.at(-1) - frames[0]) / 1000;
  const gaps = frames.slice(1).map((time, i) => time - frames[i]).filter((gap) => gap > 1);
  return { works: true, frames: frames.length, perSecond: Number((frames.length / span).toFixed(1)), busiestPerSecond: Math.max(...frames.map((start) => frames.filter((time) => time >= start && time < start + 1000).length)),
    firstPictureMs: Math.round(frames[0] - began), keyToPictureMs: waits.length ? Math.round(middle(waits)) : null, middleGapMs: gaps.length ? Math.round(middle(gaps)) : null, mbitPerSecond: Number(((all.length * 8) / span / 1e6).toFixed(2)), stream: all };
}

/** Whether the pictures can really be decoded, and aren't all black. */
function decode(stream) {
  const out = execFileSync("ffmpeg", ["-v", "error", "-f", "h264", "-i", "-", "-vf", "scale=64:36,format=gray", "-f", "rawvideo", "-"], { input: stream, maxBuffer: 512 * 1024 * 1024 });
  const size = 64 * 36;
  const light = Array.from({ length: Math.floor(out.length / size) }, (_, i) => out.subarray(i * size, (i + 1) * size).reduce((a, b) => a + b, 0) / size);
  return { decoded: light.length, blackPictures: light.filter((value) => value < 17).length };
}

async function measure(seconds) {
  console.log("Device", await info());
  const one = await shot().catch((e) => ({ error: e.message }));
  console.log("One screenshot", one.error ?? `${one.width}x${one.height}, ${Math.round(one.png.length / 1024)} KB`);
  if (!one.error) console.log("Repeated screenshots", await screenshots(Math.min(seconds, 8)));
  for (const size of [undefined, "1280x720", "960x540"]) {
    const { stream, ...result } = await video(seconds, size);
    console.log(`Video ${size ?? "own size"}`, result.works ? { ...result, ...decode(stream) } : result);
  }
  console.log("Sound", "not part of screenrecord. Android offers apps a way to capture it only from version 10");
}

/** A window with the live picture. The encoder stops after 3 minutes at most, so it starts again. */
async function watch() {
  const player = spawn("ffplay", ["-v", "error", "-window_title", "Fire TV, live without sound", "-fflags", "nobuffer", "-flags", "low_delay", "-framedrop", "-probesize", "32", "-analyzeduration", "0", "-f", "h264", "-i", "-"], { stdio: ["pipe", "ignore", "inherit"] });
  let open = true;
  player.on("close", () => (open = false));
  player.stdin.on("error", () => {});
  while (open) {
    const child = spawn(adb, on(...recorder(175, "1280x720")), { stdio: ["ignore", "pipe", "ignore"] });
    child.stdout.pipe(player.stdin, { end: false });
    await Promise.race([new Promise((done) => child.on("close", done)), new Promise((done) => player.on("close", done))]);
    child.kill();
    await sleep(300);
  }
}

const [action = "", first] = process.argv.slice(2);
try {
  if (action === "info") console.log(await info());
  else if (action === "shot") { const { png, width, height } = await shot(); writeFileSync(first ?? "firetv.png", png); console.log(`${width}x${height}`); }
  else if (action === "measure") await measure(Number(first ?? 10));
  else if (action === "watch") await watch();
  else console.log("node firetv/view.mjs info | shot <file.png> | measure [seconds] | watch");
} catch (problem) { console.error(problem.stderr?.toString().trim() || problem.message); process.exitCode = 1; }
