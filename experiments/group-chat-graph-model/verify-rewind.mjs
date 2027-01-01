// Run after building pkg/ and vendor/. No network server, audio device capture or provider.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { existsSync } from "node:fs";
import { resolve, extname, sep } from "node:path";

const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || "playwright");

// Unrelated left and right ramps make channel swaps and wrong endpoints visible.
function stereoClip(seconds) {
  const frames = Math.round(seconds * 44100);
  const data = Buffer.alloc(44 + frames * 4);
  data.write("RIFF");
  data.writeUInt32LE(data.length - 8, 4);
  data.write("WAVEfmt ", 8);
  data.writeUInt32LE(16, 16);
  data.writeUInt16LE(1, 20);
  data.writeUInt16LE(2, 22);
  data.writeUInt32LE(44100, 24);
  data.writeUInt32LE(44100 * 4, 28);
  data.writeUInt16LE(4, 32);
  data.writeUInt16LE(16, 34);
  data.write("data", 36);
  data.writeUInt32LE(frames * 4, 40);
  for (let i = 0; i < frames; i++) {
    data.writeInt16LE(i % 30001, 44 + i * 4);
    data.writeInt16LE(-(i % 29731), 46 + i * 4);
  }
  return { name: "ramps.wav", mimeType: "audio/wav", buffer: data };
}

const browser = await chromium.launch({
  executablePath: process.env.CHROME_EXECUTABLE,
  headless: true,
  args: ["--mute-audio"],
});
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 940 }, reducedMotion: "no-preference" });
  const errors = [];
  page.on("pageerror", error => { errors.push(error.message); console.error(error); });
  const root = import.meta.dirname;
  const origin = "http://127.0.0.1:8787";
  await page.route("**/*", async route => {
    const url = new URL(route.request().url());
    const path = resolve(root, "." + url.pathname);
    if (url.origin !== origin || !path.startsWith(root + sep) || route.request().method() !== "GET" || !existsSync(path)) {
      errors.push(url.href);
      return route.abort();
    }
    const type = { ".mjs": "text/javascript", ".wasm": "application/wasm" }[extname(path)];
    await route.fulfill({ path, contentType: type });
  });
  // Observe the actual decoded PCM and the buffers handed to Web Audio.
  await page.addInitScript(() => {
    window.starts = [];
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      window.starts.push(this.buffer);
      window.audioClock = this.context;
      window.lastStart = args[0];
      return start.apply(this, args);
    };
  });
  const state = () => page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary());
  const count = () => page.evaluate(() => window.starts.length);
  const home = () => page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 19));
  const press = () => page.keyboard.press("r");
  const open = async suffix => {
    await page.goto(origin + "/index.html" + suffix);
    await page.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready);
  };
  await open("");
  const parent = await state();
  assert.equal(parent.cutId, "w0@c19");
  await press();
  const award = await state();
  assert.equal(award.cutId, "w0@c16");
  assert.equal(award.inspectorPinned, true);
  assert.equal(award.dispatchIntentCount, 1);
  assert.match(await page.locator('[data-testid="award-bid-table"]').innerText(), /agy\s+95\s+−20\s+75\s+85[\s\S]+codex\s+88\s+0\s+88\s+85\s+Winner/);
  assert.equal(await count(), 0);
  assert.ok(await page.locator("#rewind-preview").isHidden());
  await page.getByRole("button", { name: /Fork & ask @agy/ }).click();
  assert.notEqual((await state()).worldlineId, "w0");
  await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.triggerSmartStep());
  assert.match(await page.locator("#left-transcript-pane").innerText(), /agy is typing/);
  await home();
  assert.equal((await state()).stateRootHex, parent.stateRootHex);

  await open("?preview=rewind");
  await press();
  await page.waitForFunction(() => window.starts.length === 1);
  assert.equal(await page.locator("#rewind-status").innerText(), "Rewind cue");
  await home();
  await page.evaluate(() => { window.starts.length = 0; });
  const file = page.locator("#rewind-wav");
  await file.setInputFiles(stereoClip(0.16));
  await page.waitForFunction(() => document.querySelector("#rewind-status").textContent.includes("Clip ready"));
  await press();
  assert.equal((await state()).stateRootHex, award.stateRootHex);
  assert.equal(await page.locator("#rewind-strip").isVisible(), true);
  await page.waitForFunction(() => window.starts.length === 2);
  const matches = () => page.evaluate(() => {
    const [src, dst] = window.starts.slice(-2);
    if (src.numberOfChannels !== 2 || dst.numberOfChannels !== 2) return false;
    return [0, 1].every(i => {
      const original = src.getChannelData(i);
      return dst.getChannelData(i).every((sample, n) => sample === original[dst.length - 1 - n]);
    });
  });
  assert.ok(await page.evaluate(() => window.starts[0].length === window.starts[1].length));
  assert.ok(await matches(), "each channel must be exactly reversed");
  await home();
  assert.ok(await page.locator("#rewind-strip").isHidden());
  assert.equal(await page.locator("#graph-svg").evaluate(node => node.style.filter), "");

  await file.setInputFiles(stereoClip(10));
  await page.waitForFunction(() => window.starts.length === 3);
  await page.waitForFunction(() => window.audioClock.currentTime - window.lastStart > 0.1);
  await press();
  await page.waitForFunction(() => window.starts.length === 4);
  assert.ok(await page.evaluate(() => window.starts[3].duration > 0 && window.starts[3].duration < 3));
  assert.ok(await matches(), "mid-clip rewind must only include frames before stop");
  await home();
  await page.locator("#rewind-mute").click();
  assert.equal(await page.locator("#rewind-status").innerText(), "Preview muted");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await press();
  assert.equal((await state()).cutId, "w0@c16");
  assert.ok(await page.locator("#rewind-strip").isHidden());
  await press();
  await press();
  assert.ok(await page.locator("#btn-rewind").isDisabled());
  assert.equal(await count(), 4);
  assert.deepEqual(errors, []);
  console.log("Verified offline seek, pin, fork, unchanged parent, stereo reversal, early stop, mute and reduced motion.");
} finally {
  await browser.close();
}
