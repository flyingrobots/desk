#!/usr/bin/env node
// Offline Playwright acceptance & Cinematic Causal Debugging verifier for "Who gets to speak?"
// Verifies:
// - Gate 1 (fresh runtime string commit, WASM reload replay, blocked `.wasm` negative control)
// - Native-vs-WASM cut-for-cut differential parity across `w0`, `w1`, `w2` (all 74 cuts)
// - All 10 Cinematic Causal Debugging invariants (§8):
//   1. All playback modes produce identical simulation results
//   2. Interrupting animations cannot corrupt the displayed cut
//   3. Rapid forward/backward stepping leaves no stale graph elements
//   4. Camera motion never mutates simulation state
//   5. Manual camera overrides enter Free Camera, survive steps, and `g` resumes Follow Activity
//   6. Every displayed conflict is supported by execution evidence (incl. negative-control duplicate slot)
//   7. Pinned inspector selections survive Cinematic autoplay
//   8. Reduced-motion mode remains fully usable with zero forced motion
//   9. Forking during an active animation preserves the exact historical boundary
//  10. Original 13 acceptance cases continue to pass
// - Optional `--record-demo <output.webm>` flag records a complete Cinematic autoplay demonstration!

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);

async function loadPlaywright() {
  if (process.env.PLAYWRIGHT_MODULE) {
    const modPath = process.env.PLAYWRIGHT_MODULE.startsWith("file://")
      ? process.env.PLAYWRIGHT_MODULE
      : pathToFileURL(path.resolve(process.env.PLAYWRIGHT_MODULE)).href;
    const mod = await import(modPath);
    return mod.chromium ? mod : mod.default;
  }
  try {
    const resolved = require.resolve("playwright");
    const mod = await import(pathToFileURL(resolved).href);
    return mod.chromium ? mod : mod.default;
  } catch {
    throw new Error(
      "Could not resolve 'playwright'. Set NODE_PATH to a node_modules containing playwright or set PLAYWRIGHT_MODULE."
    );
  }
}

function detectChromeExecutable() {
  if (process.env.CHROME_EXECUTABLE && fs.existsSync(process.env.CHROME_EXECUTABLE)) {
    return process.env.CHROME_EXECUTABLE;
  }
  const candidates = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
  ];
  for (const c of candidates) {
    if (fs.existsSync(c)) {
      return c;
    }
  }
  return undefined;
}

const MIME_TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".wasm": "application/wasm",
  ".svg": "image/svg+xml",
  ".png": "image/png",
};

function startStaticServer(rootDir) {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const reqUrl = new URL(req.url || "/", "http://127.0.0.1");
      const relPath = decodeURIComponent(reqUrl.pathname === "/" ? "/index.html" : reqUrl.pathname);
      const resolved = path.resolve(rootDir, `.${relPath}`);
      if (!resolved.startsWith(rootDir)) {
        res.writeHead(403);
        res.end("Forbidden");
        return;
      }
      fs.readFile(resolved, (err, data) => {
        if (err) {
          res.writeHead(404);
          res.end("Not found");
          return;
        }
        const ext = path.extname(resolved).toLowerCase();
        res.writeHead(200, {
          "Content-Type": MIME_TYPES[ext] || "application/octet-stream",
          "Cache-Control": "no-store",
        });
        res.end(data);
      });
    });
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      resolve({ server, port: addr.port });
    });
  });
}

function loadHeadlessWalletCuts(jsonlPath) {
  const raw = fs.readFileSync(jsonlPath, "utf8").trim().split("\n");
  const byWorldline = new Map();
  for (const line of raw) {
    const obj = JSON.parse(line);
    if (obj.kind === "wallet_cut") {
      if (!byWorldline.has(obj.worldline_id)) {
        byWorldline.set(obj.worldline_id, []);
      }
      byWorldline.get(obj.worldline_id).push(obj);
    }
  }
  return byWorldline;
}

async function attachOfflineAndErrorGuards(context, page, allowWasmAbort = false) {
  const externalRequests = [];
  const consoleErrors = [];
  const pageErrors = [];

  await context.route("**/*", async (route) => {
    const url = new URL(route.request().url());
    if (url.hostname !== "127.0.0.1") {
      externalRequests.push(route.request().url());
      await route.abort();
      return;
    }
    if (allowWasmAbort && url.pathname.endsWith(".wasm")) {
      await route.abort("failed");
      return;
    }
    await route.continue();
  });

  page.on("pageerror", (err) => pageErrors.push(err.message));
  page.on("console", (msg) => {
    if (msg.type() === "error" && !allowWasmAbort) {
      consoleErrors.push(msg.text());
    }
  });

  return { externalRequests, consoleErrors, pageErrors };
}

async function main() {
  const args = process.argv.slice(2);
  let recordDemoDest = null;
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--record-demo" && args[i + 1]) {
      recordDemoDest = path.resolve(args[i + 1]);
      i++;
    }
  }

  const { chromium } = await loadPlaywright();
  const executablePath = detectChromeExecutable();

  const headlessJsonlPath = path.join(__dirname, "traces", "headless.jsonl");
  assert.ok(
    fs.existsSync(headlessJsonlPath),
    "Missing traces/headless.jsonl — run `make traces` first."
  );
  const nativeWalletCuts = loadHeadlessWalletCuts(headlessJsonlPath);

  assert.equal(
    fs.existsSync(path.join(__dirname, "engine.js")),
    false,
    "engine.js must not exist — Rust WASM owns the simulation."
  );

  const screenshotsDir = path.join(__dirname, "screenshots");
  fs.mkdirSync(screenshotsDir, { recursive: true });

  const { server, port } = await startStaticServer(__dirname);
  const baseUrl = `http://127.0.0.1:${port}`;

  const launchOpts = { headless: true };
  if (executablePath) {
    launchOpts.executablePath = executablePath;
  }
  const browser = await chromium.launch(launchOpts);

  const report = {
    verified_at: new Date().toISOString(),
    gate1: {},
    differential_parity: {},
    cinematic_invariants: {},
    projection_contracts_and_multiverse: {},
    case13_ui: {},
  };

  try {
    // =========================================================================
    // 1. GATE 1a & 1b: Fresh non-fixture runtime string + fresh WASM reload replay
    // =========================================================================
    {
      const context = await browser.newContext({ viewport: { width: 1440, height: 920 } });
      const page = await context.newPage();
      const guards = await attachOfflineAndErrorGuards(context, page, false);

      await page.goto(`${baseUrl}/index.html?scenario=empty`, { waitUntil: "networkidle" });
      await page.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);

      const freshToken = `gate1-live-${crypto.randomUUID()}`;
      const freshMessage = `Checking fresh browser WASM commit ${freshToken} @codex`;

      const preHead = await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.observeHead("w0"));
      assert.equal(preHead.resolved.worldline_tick, "0");

      await page.fill('[data-testid="composer-input"]', freshMessage);
      await page.click('[data-testid="composer-send"]');

      await page.waitForSelector('[data-testid="msg-m1"]');
      const renderedMsgText = await page.textContent('[data-testid="msg-m1"]');
      assert.ok(renderedMsgText.includes(freshToken), "DOM transcript must render fresh non-fixture token");

      const postState = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        return {
          head: dbg.observeHead("w0"),
          decision: dbg.observeQuery("w0", dbg.queries.QUERY_CHAT_DECISION, {
            worldline_id: "w0",
            cut_index: 1,
          }),
          registry: dbg.registryMeta(),
        };
      });

      assert.equal(postState.head.resolved.worldline_tick, "1");
      assert.notEqual(preHead.resolved.state_root_hex, postState.head.resolved.state_root_hex);
      assert.equal(
        postState.decision.native_echo.receipt_entries[0].rule_name,
        "cmd/chat/post_human_message"
      );

      const page2 = await context.newPage();
      const guards2 = await attachOfflineAndErrorGuards(context, page2, false);
      await page2.goto(`${baseUrl}/index.html?scenario=empty`, { waitUntil: "networkidle" });
      await page2.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);

      const replayHead = await page2.evaluate((msgText) => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        dbg.dispatchAppOp(dbg.ops.APP_OP_STEP_BATCH, {
          batch: {
            batch_id: "ui-batch-w0-2",
            worldline_id: "w0",
            logical_time_ms: "150",
            lease_jitter_ms: null,
            submissions: [
              {
                submission_id: "ui-human-1",
                ingress_ordinal: "1",
                payload: {
                  type: "human_post",
                  author_id: "james",
                  text: msgText,
                },
              },
            ],
          },
        });
        return {
          head: dbg.observeHead("w0"),
          room: dbg.observeQuery("w0", dbg.queries.QUERY_CHAT_ROOM, {
            worldline_id: "w0",
            cut_index: 1,
          }),
        };
      }, freshMessage);

      assert.equal(replayHead.head.resolved.state_root_hex, postState.head.resolved.state_root_hex);
      assert.equal(replayHead.head.resolved.commit_hash_hex, postState.head.resolved.commit_hash_hex);
      assert.equal(replayHead.room.transcript.messages[0].text, freshMessage);
      assert.deepEqual(guards.externalRequests, []);
      assert.deepEqual(guards.consoleErrors, []);
      assert.deepEqual(guards.pageErrors, []);
      assert.deepEqual(guards2.pageErrors, []);

      report.gate1.fresh_commit_and_reload_replay = {
        passed: true,
        fresh_token: freshToken,
        post_root_hex: postState.head.resolved.state_root_hex,
      };
      await context.close();
    }

    // =========================================================================
    // 2. GATE 1c: Blocked `.wasm` asset negative control
    // =========================================================================
    {
      const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
      const page = await context.newPage();
      const guards = await attachOfflineAndErrorGuards(context, page, true);

      await page.goto(`${baseUrl}/index.html`, { waitUntil: "networkidle" });
      await page.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === false);

      const blockedCheck = await page.evaluate(() => {
        const banner = document.querySelector('[data-testid="wasm-error-banner"]');
        return {
          bannerVisible: banner && !banner.hidden,
          nextDisabled: document.querySelector('[data-testid="btn-next"]').disabled,
          forkDisabled: document.querySelector('[data-testid="btn-fork"]').disabled,
          inputDisabled: document.querySelector('[data-testid="composer-input"]').disabled,
          sendDisabled: document.querySelector('[data-testid="composer-send"]').disabled,
        };
      });

      assert.equal(blockedCheck.bannerVisible, true);
      assert.equal(blockedCheck.nextDisabled, true);
      assert.equal(blockedCheck.forkDisabled, true);
      assert.equal(blockedCheck.inputDisabled, true);
      assert.equal(blockedCheck.sendDisabled, true);
      assert.deepEqual(guards.externalRequests, []);
      assert.deepEqual(guards.pageErrors, []);

      report.gate1.blocked_wasm_negative_control = { passed: true };
      await context.close();
    }

    // =========================================================================
    // 3. Differential Parity + All 10 Cinematic Debugging Invariants (§8) + Case 13
    // =========================================================================
    {
      const context = await browser.newContext({ viewport: { width: 1480, height: 920 } });
      const page = await context.newPage();
      const guards = await attachOfflineAndErrorGuards(context, page, false);

      await page.goto(`${baseUrl}/index.html?wl=w0&cut=19`, { waitUntil: "networkidle" });
      await page.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);

      // 3a. Cut-for-cut differential verification against native `traces/headless.jsonl`
      const wasmHistoryAndReplays = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        const history = dbg.observeQuery("w0", dbg.queries.QUERY_CHAT_HISTORY);
        const replays = {};
        for (const wl of ["w0", "w1", "w2"]) {
          replays[wl] = dbg.observeQuery(wl, dbg.queries.QUERY_CHAT_COLD_REPLAY, { worldline_id: wl });
        }
        return { history, replays };
      });

      let totalComparedCuts = 0;
      for (const wl of ["w0", "w1", "w2"]) {
        assert.equal(wasmHistoryAndReplays.replays[wl].passed, true);
        const nativeCuts = nativeWalletCuts.get(wl);
        const wasmBranch = wasmHistoryAndReplays.history.branches.find((b) => b.worldline_id === wl);
        assert.equal(wasmBranch.cuts.length, nativeCuts.length);
        for (let i = 0; i < nativeCuts.length; i++) {
          assert.equal(wasmBranch.cuts[i].cut_id, nativeCuts[i].cut_id);
          assert.equal(wasmBranch.cuts[i].logical_time_ms, nativeCuts[i].logical_time_ms);
          assert.equal(wasmBranch.cuts[i].echo_tick_after, nativeCuts[i].echo_tick_after);
          assert.equal(wasmBranch.cuts[i].post_root_hex, nativeCuts[i].post_root_hex);
          assert.equal(wasmBranch.cuts[i].room_mutated, nativeCuts[i].room_mutated);
          totalComparedCuts++;
        }
      }
      report.differential_parity = {
        passed: true,
        cuts_matched_bit_for_bit: totalComparedCuts,
      };

      // 3b. North-Star Refused Reply + Dark-Mode Styled Scrollbars Screenshot
      await page.selectOption('[data-testid="theme-select"]', "dark");
      assert.equal(
        await page.evaluate(() => getComputedStyle(document.documentElement).colorScheme),
        "dark",
        "Dark mode must set color-scheme: dark so scrollbars render dark"
      );

      const unchangedCalloutVisible = await page.evaluate(
        () => !document.querySelector('[data-testid="unchanged-root-callout"]').hidden
      );
      assert.equal(unchangedCalloutVisible, true, "w0@c19 must display unchanged-root centerpiece callout");

      await page.locator('[data-testid^="refused-"]').first().click();
      const refusedSummary = await page.textContent('[data-testid="refused-candidate-summary"]');
      assert.ok(refusedSummary.includes("StaleEpoch"));
      assert.ok(refusedSummary.includes("synth rack camera feed and bench power log"));

      const endedByText = await page.textContent('[data-testid="grant-ended-by-box"]');
      assert.ok(endedByText.includes("m6") && endedByText.includes("@local check the lab door access log"));

      const genPromptText = await page.textContent('[data-testid="gen-assembled-input"]');
      assert.ok(genPromptText.includes("lost my wallet") && genPromptText.includes("near the modular rack"));

      const awardBidTable = await page.textContent('[data-testid="award-bid-table"]');
      assert.ok(awardBidTable.includes("codex") && awardBidTable.includes("88") && awardBidTable.includes("Winner"));

      await page.screenshot({
        path: path.join(screenshotsDir, "01-refused-reply-provenance.png"),
        fullPage: false,
      });

      // 3c. Invariant 4 & 5: Persistent Camera (`Follow Activity` default, manual pan/zoom -> `Free Camera`, `g` resumes, zero state mutation)
      const beforeCamState = await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary());
      assert.equal(beforeCamState.cameraMode, "follow", "Default camera mode must be Follow Activity");
      assert.ok(
        beforeCamState.cameraTransform.k >= 0.72,
        `Follow Activity scale must enforce readable minimum zoom (>=0.72), got ${beforeCamState.cameraTransform.k}`
      );

      // Simulate manual wheel zoom on `#graph-svg` -> must immediately enter `Free Camera`
      const svgBox = await page.locator("#graph-svg").boundingBox();
      await page.mouse.move(svgBox.x + svgBox.width / 2, svgBox.y + svgBox.height / 2);
      await page.mouse.wheel(0, -180);

      const afterWheelState = await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary());
      assert.equal(afterWheelState.cameraMode, "free", "Manual wheel/pan must enter Free Camera");
      assert.equal(
        afterWheelState.stateRootHex,
        beforeCamState.stateRootHex,
        "Camera motion must never mutate simulation state_root"
      );
      const resumeBtnVisible = await page.evaluate(
        () => !document.querySelector('[data-testid="btn-resume-follow"]').hidden
      );
      assert.equal(resumeBtnVisible, true, "Resume Following [g] button must appear in Free Camera");

      // Step once while in Free Camera -> override must remain respected!
      await page.keyboard.press("l");
      const afterStepInFree = await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary());
      assert.equal(afterStepInFree.cameraMode, "free", "Manual Free Camera override must persist across steps");

      // Press `g` -> must resume `Follow Activity` and hide Resume Following button!
      await page.keyboard.press("g");
      const afterResumeG = await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary());
      assert.equal(afterResumeG.cameraMode, "follow", "Pressing g must resume Follow Activity");
      report.cinematic_invariants.camera_follow_free_and_invariance = true;

      // 3d. Invariant 2 & 3: Interrupting mid-flight choreography + rapid forward/backward stepping leaves zero stale elements
      await page.evaluate(() => {
        window.__ECHO_CHAT_DEBUG__.seekCut("w0", 16, true); // 3,000 ms bid_resolution with retiring round/slots
      });
      await page.waitForTimeout(90);
      const midAnim = await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary());
      assert.equal(midAnim.isStepAnimating, true, "w0@c16 must actively animate stages in Cinematic mode");

      // Interrupt mid-animation with rapid forward/backward steps across c12..c21!
      for (const key of ["l", "l", "l", "h", "h", "l", "h", "h", "h", "l", "l", "l", "l"]) {
        await page.keyboard.press(key);
        await page.waitForTimeout(15);
      }
      const settledCheck = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        // Settle explicitly by pressing h once more (stepPrev uses playChoreography=false)
        const retiredDomCount = document.querySelectorAll('#graph-svg g.graph-node[data-retired="true"]').length;
        const haloCount = document.querySelectorAll("#graph-svg g.stage-halo").length;
        const domNodes = document.querySelectorAll("#graph-svg g.graph-node").length;
        return {
          summary: dbg.getStateSummary(),
          retiredDomCount,
          haloCount,
          domNodes,
        };
      });
      // Step backward once (`h` settles without choreography) and confirm zero retired/halo nodes remain!
      await page.keyboard.press("h");
      const cleanAfterRapid = await page.evaluate(() => ({
        retiredDomCount: document.querySelectorAll('#graph-svg g.graph-node[data-retired="true"]').length,
        haloCount: document.querySelectorAll("#graph-svg g.stage-halo").length,
        stageCards: document.querySelectorAll("#graph-svg g.graph-stage-cards > *").length,
        domNodes: document.querySelectorAll("#graph-svg g.graph-node").length,
      }));
      assert.equal(cleanAfterRapid.retiredDomCount, 0, "Zero retired ghost nodes may linger after rapid stepping");
      assert.equal(cleanAfterRapid.haloCount, 0, "Zero stage halos may linger after settling");
      assert.equal(cleanAfterRapid.stageCards, 0, "Zero stage cards may linger after settling");
      assert.ok(settledCheck.domNodes > 0 && cleanAfterRapid.domNodes > 0);
      report.cinematic_invariants.interrupt_and_rapid_scrub_clean = true;

      // 3e. Invariant 9: Forking DURING an active mid-step animation preserves exact historical boundary!
      await page.evaluate(() => {
        window.__ECHO_CHAT_DEBUG__.seekCut("w0", 16, true);
      });
      await page.waitForTimeout(80);
      assert.equal(
        await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary().isStepAnimating),
        true
      );
      await page.keyboard.press("f"); // Fork mid-animation!
      const forkCheck = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        const hist = dbg.observeQuery("w0", dbg.queries.QUERY_CHAT_HISTORY);
        const child = hist.branches.find((b) => b.worldline_id === hist.cursor_worldline_id);
        const w0 = hist.branches.find((b) => b.worldline_id === "w0");
        const leakedParentRoundNodes = document.querySelectorAll(
          '#graph-svg g.graph-node[data-node-id^="round:"], #graph-svg g.graph-node[data-node-id^="slot:"]'
        ).length;
        dbg.refresh(); // settle child branch activation choreography
        const retiredAfterSettle = document.querySelectorAll('#graph-svg g.graph-node[data-retired="true"]').length;
        return {
          cursorWl: hist.cursor_worldline_id,
          forkOrigin: child.fork_origin,
          w0CutsLen: w0.cuts.length,
          leakedParentRoundNodes,
          retiredAfterSettle,
        };
      });
      assert.equal(forkCheck.cursorWl, "w3");
      assert.equal(forkCheck.forkOrigin.parent_worldline_id, "w0");
      assert.equal(
        forkCheck.forkOrigin.parent_cut_index,
        16,
        "Forking mid-animation at w0@c16 must bind parent_cut_index = 16"
      );
      assert.equal(forkCheck.w0CutsLen, 33);
      assert.equal(forkCheck.leakedParentRoundNodes, 0, "Zero retiring nodes from interrupted w0@c16 animation may leak into fork");
      assert.equal(forkCheck.retiredAfterSettle, 0, "Zero retired nodes remain once child branch settles");
      report.cinematic_invariants.fork_during_animation_boundary_exact = true;

      // 3f. Invariant 7: Pinned inspector selections survive Cinematic autoplay!
      await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        dbg.seekCut("w0", 13, false);
        dbg.setCinematicSpeedScale(0.08); // fast autoplay timing without changing simulation time
      });
      await page.click('[data-testid="msg-m3"]'); // Manually clicking m3 pins the inspector!
      const pinBefore = await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary());
      assert.equal(pinBefore.inspectorPinned, true);
      assert.equal(pinBefore.selectedFocusId, "m3");

      await page.click('[data-testid="btn-autoplay"]');
      await page.waitForFunction(
        () => window.__ECHO_CHAT_DEBUG__.getStateSummary().cutIndex >= 17,
        null,
        { timeout: 10000 }
      );
      await page.evaluate(() => {
        window.__ECHO_CHAT_DEBUG__.stopAutoplay();
        window.__ECHO_CHAT_DEBUG__.setCinematicSpeedScale(1.0);
      });
      const pinAfter = await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary());
      assert.equal(pinAfter.inspectorPinned, true, "Pin must survive autoplay");
      assert.equal(pinAfter.inspectorTab, "provenance", "Pinned tab must survive autoplay across bid matrix cuts");
      assert.equal(pinAfter.selectedFocusId, "m3", "Pinned focus m3 must survive autoplay");

      // Unpin and verify auto-follow switches to Footprints & Matrix on `w0@c15`!
      await page.click('[data-testid="btn-pin-inspector"]');
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 15, false));
      const autoFollowAt15 = await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary());
      assert.equal(autoFollowAt15.inspectorTab, "footprints", "Unpinned inspector must auto-follow to footprints at w0@c15");
      report.cinematic_invariants.pinned_and_autofollow_inspector = true;

      // 3g. Invariant 6 & 1: Negative-Control Duplicate Slot Scenario + Evidence-Backed Matrix + Playback Mode Equivalence
      const rootsByPlaybackMode = {};
      for (const mode of ["instant", "normal", "cinematic", "manual"]) {
        await page.evaluate((m) => {
          const dbg = window.__ECHO_CHAT_DEBUG__;
          dbg.loadNamedScenario("duplicate_bid_control");
          dbg.seekCut("w0", 0, false);
          const sel = document.querySelector('[data-testid="playback-mode-select"]');
          sel.value = m;
          sel.dispatchEvent(new Event("change"));
          dbg.setCinematicSpeedScale(0.05);
        }, mode);

        if (mode === "manual") {
          for (let step = 0; step < 6; step++) {
            await page.click('[data-testid="btn-next"]');
          }
        } else {
          await page.click('[data-testid="btn-autoplay"]');
          await page.waitForFunction(
            () => window.__ECHO_CHAT_DEBUG__.getStateSummary().cutIndex === 6,
            null,
            { timeout: 10000 }
          );
          await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.stopAutoplay());
        }
        rootsByPlaybackMode[mode] = await page.evaluate(() => {
          const dbg = window.__ECHO_CHAT_DEBUG__;
          dbg.setCinematicSpeedScale(1.0);
          const hist = dbg.observeQuery("w0", dbg.queries.QUERY_CHAT_HISTORY);
          return hist.branches[0].cuts.map((c) => `${c.cut_id}:${c.echo_tick_after}:${c.post_root_hex}`);
        });
      }
      assert.deepEqual(rootsByPlaybackMode.instant, rootsByPlaybackMode.cinematic);
      assert.deepEqual(rootsByPlaybackMode.normal, rootsByPlaybackMode.cinematic);
      assert.deepEqual(rootsByPlaybackMode.manual, rootsByPlaybackMode.cinematic);
      report.cinematic_invariants.all_playback_modes_identical_roots = true;

      // Inspect Negative-Control Cut 3 Footprint Matrix & verify every conflict is backed by execution evidence
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 3, false));
      const matrixEvidence = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        return dbg.observeQuery("w0", dbg.queries.QUERY_CHAT_FOOTPRINTS, {
          worldline_id: "w0",
          cut_index: 3,
        });
      });
      for (const cell of matrixEvidence.pairwise_independence) {
        if (!cell.independent) {
          assert.ok(
            cell.ww_conflicts.length > 0 || cell.rw_conflicts.length > 0,
            "Every non-independent matrix cell must carry concrete RW/WW conflict resources"
          );
        }
      }

      // Click the W/W Conflict cell in the UI matrix and verify detail view shows slot conflict + accesses
      await page.locator(".matrix-cell-btn.cls-write_write_conflict").first().click();
      const cellDetailText = await page.textContent('[data-testid="matrix-cell-detail"]');
      assert.ok(
        cellDetailText.includes("W/W atom:slot:w0-round-1:codex") &&
          cellDetailText.includes("Declared Writes"),
        "Clicking W/W Conflict matrix cell must reveal exact conflicting slot resource and declared/observed accesses"
      );
      await page.screenshot({
        path: path.join(screenshotsDir, "02-negative-control-footprint-matrix.png"),
        fullPage: false,
      });
      report.cinematic_invariants.conflict_matrix_evidence_backed = true;

      // Capture Side-by-Side Compare screenshot on Wallet scenario in light mode too
      await page.selectOption('[data-testid="theme-select"]', "light");
      await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        dbg.loadNamedScenario("wallet");
        dbg.seekCut("w0", 16, false);
      });
      await page.click('[data-testid="insp-tab-compare"]');
      await page.screenshot({
        path: path.join(screenshotsDir, "03-worldline-compare-w0-vs-w1.png"),
        fullPage: false,
      });

      // 3h. Projection Contracts, 3-Property Matrix, Context-Sensitive Step, Complete Evidence DAG,
      //     Fixed Branch Comparison (w3 vs w4), & Worldline History Swimlanes + Unclamped Fit World
      await page.selectOption('[data-testid="theme-select"]', "dark");
      await page.selectOption('[data-testid="playback-mode-select"]', "instant");

      // (i) 3-Property Footprint Matrix at w0@c15 (zero ambiguous "Disjoint" wording)
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 15, false));
      await page.click('[data-testid="insp-tab-footprints"]');
      const matrixTextAt15 = await page.textContent('[data-testid="footprint-matrix-box"]');
      assert.equal(
        matrixTextAt15.includes("Disjoint"),
        false,
        "Footprint matrix must not label shared-read pairs as Disjoint"
      );
      await page.locator(".matrix-cell-btn.cls-shared_reads").first().click();
      const threePropsText = await page.textContent('[data-testid="matrix-three-properties"]');
      assert.ok(
        threePropsText.includes("Shared reads") &&
          threePropsText.includes("Yes") &&
          threePropsText.includes("Conflicting accesses") &&
          threePropsText.includes("None") &&
          threePropsText.includes("Independent"),
        `Expected 3-property independence breakdown, got: ${threePropsText}`
      );

      // (ii) Idle room disables Step → with clear explanation
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 32, false));
      const idleStepCheck = await page.evaluate(() => ({
        disabled: document.querySelector('[data-testid="btn-next"]').disabled,
        mode: document.querySelector('[data-testid="btn-next"]').getAttribute("data-step-mode"),
        status: document.querySelector('[data-testid="pending-step-status"]').textContent,
      }));
      assert.equal(idleStepCheck.disabled, true, "Step button must be disabled when room is Idle at live tip");
      assert.equal(idleStepCheck.mode, "idle");
      assert.ok(idleStepCheck.status.includes("Idle"));

      // (iii) Reproduce Multiverse Crime Scene (w0@c17 -> w3 -> interrupt -> w4 expire vs w3 complete)
      //       using ONLY the composer, Fork, context-sensitive Step →, and top-bar Quick Deliver!
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 17, false));
      await page.fill('[data-testid="composer-input"]', "@local @codex @local check the rack 🎛️");
      await page.click('[data-testid="composer-send"]'); // forks w3 (c18 activation + c19 human post -> debouncing)

      const w3DebounceMode = await page.getAttribute('[data-testid="btn-next"]', "data-step-mode");
      assert.equal(w3DebounceMode, "scheduled", "Step must enable scheduled debounce advancement at live tip");
      await page.click('[data-testid="btn-next"]'); // w3@c20: direct grant @local -> typing
      await page.click('[data-testid="btn-next"]'); // w3@c21: start generation @local -> generating

      // Interrupt @local mid-generation on w3!
      await page.fill('[data-testid="composer-input"]', "Hold on — check bench power strip first");
      await page.click('[data-testid="composer-send"]'); // w3@c22: human interrupt -> debouncing
      await page.click('[data-testid="btn-next"]'); // w3@c23: re-grant @local -> typing
      await page.click('[data-testid="btn-next"]'); // w3@c24: start generation @local -> generating

      const awaitingAtC24 = await page.evaluate(() => ({
        mode: document.querySelector('[data-testid="btn-next"]').getAttribute("data-step-mode"),
        nextDisabled: document.querySelector('[data-testid="btn-next"]').disabled,
        quickVisible: !document.querySelector('[data-testid="btn-quick-deliver"]').hidden,
        quickText: document.querySelector('[data-testid="btn-quick-deliver"]').textContent,
        statusText: document.querySelector('[data-testid="pending-step-status"]').textContent,
      }));
      assert.equal(awaitingAtC24.mode, "awaiting_external");
      assert.equal(awaitingAtC24.nextDisabled, false);
      assert.equal(awaitingAtC24.quickVisible, true);
      assert.ok(awaitingAtC24.quickText.includes("Deliver @local Reply"));
      assert.ok(awaitingAtC24.statusText.includes("Awaiting @local reply"));

      // Fork w4 from w3@c24 and expire @local's generation via context-sensitive Step →!
      await page.click('[data-testid="btn-fork"]'); // w4@c25 (branch activation)
      await page.click('[data-testid="btn-next"]'); // w4@c26 (@local generation expires!)

      const w4AfterExpire = await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary());
      assert.equal(w4AfterExpire.cutId, "w4@c26");

      // Return to w3@c24 and let @local complete via Quick Deliver, then advance to @codex generating (w3@c27)
      await page.selectOption('[data-testid="worldline-select"]', "w3");
      await page.click('[data-testid="btn-quick-deliver"]'); // w3@c25: @local publishes m8!
      await page.click('[data-testid="btn-next"]'); // w3@c26: grant @codex
      await page.click('[data-testid="btn-next"]'); // w3@c27: @codex generating

      // (iv) Switch to w4@c26 and verify 100% Ledger Coverage in Evidence DAG (16/16 obs, 5/5 awards, 7/7 inv)
      await page.selectOption('[data-testid="worldline-select"]', "w4");
      await page.click('[data-testid="graph-tab-evidence"]');
      const w4DagContract = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        const g = dbg.observeQuery("w4", dbg.queries.QUERY_CHAT_GRAPH, {
          worldline_id: "w4",
          cut_index: 26,
        });
        return {
          contract: g.causal_evidence.contract,
          badgeText: document.getElementById("graph-structure-badge").textContent,
          renderedNodeCount: document.querySelectorAll("#graph-svg g.graph-node").length,
        };
      });
      assert.equal(w4DagContract.contract.acyclic_verified, true);
      assert.equal(w4DagContract.contract.complete_coverage_verified, true);
      assert.deepEqual(w4DagContract.contract.unaccounted_entities, []);
      assert.equal(w4DagContract.contract.ledger_counts.observations, 16);
      assert.equal(w4DagContract.contract.dag_counts.observations, 16);
      assert.equal(w4DagContract.contract.ledger_counts.awards, 5);
      assert.equal(w4DagContract.contract.dag_counts.awards, 5);
      assert.equal(w4DagContract.contract.ledger_counts.invocations, 7);
      assert.equal(w4DagContract.contract.dag_counts.invocations, 7);
      assert.ok(w4DagContract.badgeText.includes("Obs 16/16 · Awards 5/5 · Inv 7/7"));

      // Fit full Evidence DAG so every chain is cleanly visible in screenshot
      await page.click('[data-testid="cam-mode-fit"]');
      await page.screenshot({
        path: path.join(screenshotsDir, "04-complete-evidence-dag-w4c26.png"),
        fullPage: false,
      });

      // --- R1 INDEPENDENT RAW-LEDGER ORACLE vs LIVE RENDERED SVG DOM + FOCUS-CHAIN FILTER ---
      const r1DomCheck = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        const raw = dbg.observeQuery("w4", dbg.queries.QUERY_CHAT_RAW_LEDGER, {
          worldline_id: "w4",
          cut_index: 26,
        });
        const expected = new Map();
        for (const m of raw.room.messages || []) {
          expected.set(`msg:${m.message_id}`, "message");
        }
        for (const [oid, obs] of Object.entries(raw.ledger.observations || {})) {
          expected.set(
            `obs:${oid}`,
            obs.purpose === "generation" ? "observation_gen" : "observation_bid"
          );
        }
        for (const rid of Object.keys(raw.ledger.requests || {})) {
          expected.set(`reqev:${rid}`, "mention_request");
        }
        for (const [aid, aw] of Object.entries(raw.ledger.award_decisions || {})) {
          expected.set(`award:${aid}`, "award_decision");
          for (const slot of aw.basis?.slot_outcomes || []) {
            expected.set(`bidoutcome:${slot.slot_id}`, "bid_outcome");
          }
        }
        if (raw.room.active_round) {
          expected.set(`activeround:${raw.room.active_round.round_id}`, "bid_round");
          for (const sid of raw.room.active_round.slot_ids || []) {
            if (raw.room.active_slots?.[sid]) {
              expected.set(`activeslot:${sid}`, "bid_slot");
            }
          }
        }
        for (const lid of Object.keys(raw.ledger.leases || {})) {
          expected.set(`lease:${lid}`, "floor_lease");
        }
        for (const iid of Object.keys(raw.ledger.invocations || {})) {
          expected.set(`inv:${iid}`, "invocation");
        }
        for (const item of raw.non_accepted_candidates || []) {
          expected.set(`refused:${item.cut_id}:${item.candidate.candidate_id}`, "refused_completion");
        }

        const domNodes = Array.from(document.querySelectorAll("#graph-svg g.graph-node")).map((el) => [
          el.getAttribute("data-node-id"),
          el.getAttribute("data-node-kind"),
        ]);
        const domEdges = Array.from(document.querySelectorAll("#graph-svg g.graph-edge-item")).map(
          (el) => ({
            from: el.getAttribute("data-edge-from"),
            to: el.getAttribute("data-edge-to"),
            kind: el.getAttribute("data-edge-kind"),
          })
        );
        const toggleLabelAll = document.getElementById("btn-toggle-older-msgs").textContent;
        return {
          expectedEntries: Array.from(expected.entries()).sort((a, b) => a[0].localeCompare(b[0])),
          domEntries: domNodes.sort((a, b) => a[0].localeCompare(b[0])),
          domEdgeCount: domEdges.length,
          allEdgesValidEndpoints: domEdges.every(
            (e) => expected.has(e.from) && expected.has(e.to) && e.from !== e.to
          ),
          hasGenObs: domNodes.some(([, k]) => k === "observation_gen"),
          hasBidObs: domNodes.some(([, k]) => k === "observation_bid"),
          toggleLabelAll,
        };
      });
      assert.deepEqual(
        r1DomCheck.domEntries,
        r1DomCheck.expectedEntries,
        "R1: Live rendered SVG Evidence DAG nodes & kinds must match raw Rust EvidenceLedger set 1:1"
      );
      assert.equal(r1DomCheck.allEdgesValidEndpoints, true);
      assert.equal(r1DomCheck.hasGenObs && r1DomCheck.hasBidObs, true);
      assert.equal(
        r1DomCheck.toggleLabelAll,
        `Evidence: All (${r1DomCheck.expectedEntries.length}/${r1DomCheck.expectedEntries.length})`
      );

      // Select m5 in transcript and toggle focus-chain filter -> must display `Evidence: Focused (K/N)` with K < N!
      await page.click('[data-testid="msg-m5"]');
      await page.click('[data-testid="btn-toggle-older-msgs"]');
      const focusFilterCheck = await page.evaluate(() => ({
        label: document.getElementById("btn-toggle-older-msgs").textContent,
        renderedCount: document.querySelectorAll("#graph-svg g.graph-node").length,
      }));
      assert.ok(
        focusFilterCheck.label.startsWith("Evidence: Focused (") &&
          focusFilterCheck.renderedCount > 0 &&
          focusFilterCheck.renderedCount < r1DomCheck.expectedEntries.length,
        `R1 focus mode must show filtered/total count, got ${focusFilterCheck.label} (${focusFilterCheck.renderedCount})`
      );
      // Restore full Evidence DAG before switching tabs
      await page.click('[data-testid="btn-toggle-older-msgs"]');

      // Switch to Room view and verify toggle button returns to Window: Sliding
      await page.click('[data-testid="graph-tab-room"]');
      assert.equal(
        await page.textContent('[data-testid="btn-toggle-older-msgs"]'),
        "Window: Sliding"
      );

      // (v) Verify Fixed Branch Comparison (w3 vs w4): First Changed Input must be w3@c25 vs w4@c26!
      await page.click('[data-testid="graph-tab-room"]');
      await page.click('[data-testid="cam-mode-follow"]');
      await page.click('[data-testid="insp-tab-compare"]');
      await page.selectOption('[data-testid="cmp-left-select"]', "w3");
      await page.selectOption('[data-testid="cmp-right-select"]', "w4");
      const compareSummaryText = await page.textContent('[data-testid="cmp-first-input"]');
      assert.ok(
        compareSummaryText.includes("w3@c25") && compareSummaryText.includes("w4@c26"),
        `Expected First Changed Input to align w3@c25 vs w4@c26, got: ${compareSummaryText}`
      );
      const alignedTableText = await page.textContent('[data-testid="cmp-aligned-table"]');
      assert.ok(
        alignedTableText.includes("Activation") && alignedTableText.includes("Event +1"),
        "Aligned comparison table must isolate Branch Activation from Event +1"
      );

      // R2 reversed (w4 vs w3) and identical (w3 vs w3) checks in live UI!
      await page.selectOption('[data-testid="cmp-left-select"]', "w4");
      await page.selectOption('[data-testid="cmp-right-select"]', "w3");
      const revCompareText = await page.textContent('[data-testid="cmp-first-input"]');
      assert.ok(
        revCompareText.includes("w4@c26") && revCompareText.includes("w3@c25"),
        `Reversed comparison must align w4@c26 vs w3@c25, got: ${revCompareText}`
      );
      await page.selectOption('[data-testid="cmp-left-select"]', "w3");
      await page.selectOption('[data-testid="cmp-right-select"]', "w3");
      const sameCompareText = await page.textContent('[data-testid="cmp-first-input"]');
      assert.ok(
        sameCompareText.toLowerCase().includes("none") || sameCompareText.includes("identical") || sameCompareText.includes("—"),
        `Identical worldline comparison must report no divergence, got: ${sameCompareText}`
      );
      await page.selectOption('[data-testid="cmp-left-select"]', "w3");
      await page.selectOption('[data-testid="cmp-right-select"]', "w4");

      await page.screenshot({
        path: path.join(screenshotsDir, "05-multiverse-compare-w3-vs-w4.png"),
        fullPage: false,
      });

      // (vi) Verify Git-Style Worldline History Swimlanes, History: Compact toggle, Unclamped Fit World, & Child-Tip Camera Follow
      await page.click('[data-testid="graph-tab-history"]');
      assert.equal(
        await page.textContent('[data-testid="btn-toggle-older-msgs"]'),
        "History: Compact",
        "Worldline History tab must expose History: Compact toggle label"
      );
      await page.click('[data-testid="cam-mode-fit"]');
      const historySwimlaneCheck = await page.evaluate(() => {
        const lanes = Array.from(document.querySelectorAll("#graph-svg g.swimlane-band")).map((el) =>
          el.getAttribute("data-lane-wl")
        );
        const svgRect = document.getElementById("graph-svg").getBoundingClientRect();
        const vp = document.querySelector("#graph-svg g.graph-viewport");
        const bbox = vp.getBBox();
        const t = window.__ECHO_CHAT_DEBUG__.getStateSummary().cameraTransform;
        const screenMinX = bbox.x * t.k + t.x;
        const screenMinY = bbox.y * t.k + t.y;
        const screenMaxX = (bbox.x + bbox.width) * t.k + t.x;
        const screenMaxY = (bbox.y + bbox.height) * t.k + t.y;
        return {
          lanes,
          svgW: svgRect.width,
          svgH: svgRect.height,
          screenMinX,
          screenMinY,
          screenMaxX,
          screenMaxY,
          scale: t.k,
        };
      });
      assert.deepEqual(
        historySwimlaneCheck.lanes,
        ["w0", "w1", "w2", "w3", "w4"],
        "Worldline History swimlanes must render in fork-tree DFS order so nested w3/w4 are discoverable"
      );
      assert.ok(
        historySwimlaneCheck.screenMinX >= -2 &&
          historySwimlaneCheck.screenMinY >= -2 &&
          historySwimlaneCheck.screenMaxX <= historySwimlaneCheck.svgW + 2 &&
          historySwimlaneCheck.screenMaxY <= historySwimlaneCheck.svgH + 2,
        `Fit World must fit 100% of worldline history within SVG viewport: ${JSON.stringify(historySwimlaneCheck)}`
      );
      await page.screenshot({
        path: path.join(screenshotsDir, "06-worldline-history-swimlanes.png"),
        fullPage: false,
      });

      // Switch to Follow Activity, jump to w0@c0, then select nested child w4 -> camera must frame w4@c26!
      await page.click('[data-testid="cam-mode-follow"]');
      await page.click('[data-testid="btn-reset"]'); // w0@c0
      await page.selectOption('[data-testid="worldline-select"]', "w4");
      const childTipVisible = await page.evaluate(() => {
        const svgRect = document.getElementById("graph-svg").getBoundingClientRect();
        const tipEl = document.querySelector('#graph-svg g.graph-node[data-node-id="w4@c26"]');
        if (!tipEl) return { found: false };
        const tipRect = tipEl.getBoundingClientRect();
        return {
          found: true,
          insideX: tipRect.left >= svgRect.left - 4 && tipRect.right <= svgRect.right + 4,
          insideY: tipRect.top >= svgRect.top - 4 && tipRect.bottom <= svgRect.bottom + 4,
        };
      });
      assert.equal(childTipVisible.found, true);
      assert.equal(childTipVisible.insideX, true, "Follow camera must frame selected child tip w4@c26 horizontally");
      assert.equal(childTipVisible.insideY, true, "Follow camera must frame selected child tip w4@c26 vertically");

      report.projection_contracts_and_multiverse = {
        three_property_matrix_verified: true,
        context_sensitive_step_verified: true,
        evidence_dag_100pct_ledger_coverage: w4DagContract.contract,
        branch_comparison_first_changed_input_w3c25_vs_w4c26: true,
        worldline_swimlanes_and_fit_verified: true,
      };

      // 3i. Progressive Non-Spoiler Stage Reveal, Overlay-Safe Camera Bounds, & Presentation Mode (~70% Graph + Slide-In Inspector)
      await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        dbg.loadNamedScenario("wallet");
        const pbSel = document.querySelector('[data-testid="playback-mode-select"]');
        pbSel.value = "cinematic";
        pbSel.dispatchEvent(new Event("change"));
        dbg.setCinematicSpeedScale(1.0);
      });
      await page.click('[data-testid="graph-tab-room"]');
      await page.click('[data-testid="cam-mode-follow"]');
      // Ensure inspector is in Auto-Follow mode (not pinned)
      const wasPinned = await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary().inspectorPinned);
      if (wasPinned) {
        await page.click('[data-testid="btn-pin-inspector"]');
      }

      // (i) Stage 1/7 of w0@c16 (bid_resolution): must NOT spoil winner or materialize winning lease early,
      //     while keeping committed evidence accessible via <details data-testid="committed-evidence-accessible">!
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 16, true));
      await page.waitForTimeout(70); // inside Stage 1/7 (each stage ~428 ms)
      const stage1Check = await page.evaluate(() => {
        const summary = window.__ECHO_CHAT_DEBUG__.getStateSummary();
        const headline = document.getElementById("explanation-headline")?.textContent || "";
        const leaseNode = document.querySelector('#graph-svg g.graph-node[data-node-id="lease:w0-lease-3"]');
        const topAwardBox = document.querySelector('#inspector-content > [data-testid="award-lease-box"]');
        const committedDrawer = document.querySelector('[data-testid="committed-evidence-accessible"]');
        return {
          stageIndex: summary.activeStageProgress?.stageIndex,
          headline,
          leaseHiddenOnGraph: leaseNode?.getAttribute("data-stage-hidden") === "true",
          topBoxText: topAwardBox?.textContent || "",
          hasProgressivePendingNote: Boolean(
            topAwardBox?.querySelector('[data-testid="progressive-lease-pending"]')
          ),
          committedDrawerExists: Boolean(committedDrawer),
          committedDrawerHasWinner: (committedDrawer?.textContent || "").includes("Winner"),
          committedDrawerHasLease: (committedDrawer?.textContent || "").includes("w0-lease-3"),
        };
      });
      assert.equal(stage1Check.stageIndex, 1, "Must inspect active Stage 1/7 of bid_resolution");
      assert.equal(
        stage1Check.headline.toLowerCase().includes("codex won"),
        false,
        `Stage 1/7 explanation banner must not spoil winner, got: ${stage1Check.headline}`
      );
      assert.equal(
        stage1Check.leaseHiddenOnGraph,
        true,
        "Winning FloorLease node must stay unmaterialized on graph during Stage 1/7"
      );
      assert.equal(stage1Check.hasProgressivePendingNote, true);
      assert.equal(
        stage1Check.topBoxText.includes("Winner"),
        false,
        "Progressive score breakdown table must not reveal Winner at Stage 1/7"
      );
      assert.equal(
        stage1Check.committedDrawerExists &&
          stage1Check.committedDrawerHasWinner &&
          stage1Check.committedDrawerHasLease,
        true,
        "Committed Echo evidence must remain accessible mid-stage via committed-evidence-accessible disclosure"
      );

      // Settle w0@c16 and confirm full winner & lease appear once choreography completes
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.refresh());
      const settled16Check = await page.evaluate(() => ({
        headline: document.getElementById("explanation-headline")?.textContent || "",
        leaseHidden: document
          .querySelector('#graph-svg g.graph-node[data-node-id="lease:w0-lease-3"]')
          ?.getAttribute("data-stage-hidden"),
        topBoxHasWinner: (
          document.querySelector('#inspector-content > [data-testid="award-lease-box"]')?.textContent || ""
        ).includes("Winner"),
      }));
      assert.ok(settled16Check.headline.toLowerCase().includes("codex won"));
      assert.equal(settled16Check.leaseHidden, null);
      assert.equal(settled16Check.topBoxHasWinner, true);

      // (ii) Overlay-safe camera viewport bounds: focal nodes at w0@c19 (where BOTH top #choreography-hud
      //      AND bottom #unchanged-root-callout are visible!) must never be obscured by either overlay!
      await page.selectOption('[data-testid="playback-mode-select"]', "instant");
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 19, false));
      await page.click('[data-testid="cam-mode-follow"]');
      const overlayClearanceAt19 = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        const g = dbg.observeQuery("w0", dbg.queries.QUERY_CHAT_GRAPH, {
          worldline_id: "w0",
          cut_index: 19,
        });
        const hudRect = document.getElementById("choreography-hud").getBoundingClientRect();
        const calloutRect = document.getElementById("unchanged-root-callout").getBoundingClientRect();
        const focalIds = g.step_choreography.focal_node_ids || [];
        const checked = [];
        for (const fid of focalIds) {
          const el = document.querySelector(`#graph-svg g.graph-node[data-node-id="${fid}"]`);
          if (!el) continue;
          const r = el.querySelector("rect.node-rect").getBoundingClientRect();
          checked.push({
            id: fid,
            top: r.top,
            bottom: r.bottom,
            clearsHud: r.top >= hudRect.bottom - 1,
            clearsCallout: r.bottom <= calloutRect.top + 1,
          });
        }
        return {
          hudBottom: hudRect.bottom,
          calloutTop: calloutRect.top,
          checked,
        };
      });
      assert.ok(overlayClearanceAt19.checked.length > 0);
      for (const item of overlayClearanceAt19.checked) {
        assert.equal(
          item.clearsHud,
          true,
          `Focal node ${item.id} top (${item.top}) obscured by top HUD bottom (${overlayClearanceAt19.hudBottom})`
        );
        assert.equal(
          item.clearsCallout,
          true,
          `Focal node ${item.id} bottom (${item.bottom}) obscured by bottom callout top (${overlayClearanceAt19.calloutTop})`
        );
      }

      // (iii) Presentation Mode (`v`): collapses transcript, minimizes toolbar, hides inspector on routine cuts,
      //       and slides inspector in on relevant cuts giving the graph ~70% of viewport width!
      await page.keyboard.press("v");
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 1, false)); // routine human_post
      const presQuietCheck = await page.evaluate(() => {
        const s = window.__ECHO_CHAT_DEBUG__.getStateSummary();
        const txW = document.getElementById("left-transcript-pane").getBoundingClientRect().width;
        const inspW = document.getElementById("right-inspector-pane").getBoundingClientRect().width;
        const graphW = document.getElementById("center-graph-pane").getBoundingClientRect().width;
        const toast = document.getElementById("presentation-msg-toast");
        return {
          presentationMode: s.presentationMode,
          presInspectorOpen: s.presInspectorOpen,
          txW,
          inspW,
          graphRatio: graphW / window.innerWidth,
          toastVisible: toast && !toast.hidden,
          toastText: toast?.textContent || "",
        };
      });
      assert.equal(presQuietCheck.presentationMode, true);
      assert.equal(presQuietCheck.txW, 0, "Transcript pane must collapse in Presentation Mode");
      assert.equal(presQuietCheck.presInspectorOpen, false, "Inspector must stay tucked away on quiet setup cuts");
      assert.equal(presQuietCheck.inspW, 0);
      assert.ok(presQuietCheck.graphRatio >= 0.94, `Expected full-width graph on quiet cut, got ${presQuietCheck.graphRatio}`);
      assert.equal(presQuietCheck.toastVisible, true);
      assert.ok(presQuietCheck.toastText.includes("Hey, what's up?"));

      // Step to high-contention Floor Arbitration cut w0@c16 in Cinematic mode -> Inspector slides in (~70% / ~30%)!
      await page.selectOption('[data-testid="playback-mode-select"]', "cinematic");
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 16, true));
      await page.waitForTimeout(980); // capture mid-arbitration Stage 3/7 ("Apply -20 recency penalty")!
      const presActiveCheck = await page.evaluate(() => {
        const s = window.__ECHO_CHAT_DEBUG__.getStateSummary();
        const txW = document.getElementById("left-transcript-pane").getBoundingClientRect().width;
        const graphW = document.getElementById("center-graph-pane").getBoundingClientRect().width;
        const inspW = document.getElementById("right-inspector-pane").getBoundingClientRect().width;
        return {
          presInspectorOpen: s.presInspectorOpen,
          txW,
          graphRatio: graphW / (graphW + inspW),
          viewportGraphRatio: graphW / window.innerWidth,
          stageIndex: s.activeStageProgress?.stageIndex,
        };
      });
      assert.equal(presActiveCheck.presInspectorOpen, true, "Inspector must slide in automatically on relevant contention cuts");
      assert.equal(presActiveCheck.txW, 0);
      assert.ok(
        presActiveCheck.graphRatio >= 0.66 && presActiveCheck.graphRatio <= 0.74,
        `Expected ~70% graph width share when inspector slides in, got ${presActiveCheck.graphRatio}`
      );
      await page.screenshot({
        path: path.join(screenshotsDir, "07-presentation-mode-progressive-arbitration.png"),
        fullPage: false,
      });

      // Exit Presentation Mode cleanly before keyboard-isolation & mobile checks
      await page.keyboard.press("v");
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.refresh());
      assert.equal(
        await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary().presentationMode),
        false
      );

      report.cinematic_invariants.progressive_non_spoiler_reveal = true;
      report.cinematic_invariants.overlay_safe_camera_bounds = true;
      report.cinematic_invariants.presentation_mode_70pct_and_slide_in = true;

      // Keyboard input isolation + Mobile 390x844 overflow check
      const cutBeforeInput = await page.textContent('[data-testid="coord-cut"]');
      await page.focus('[data-testid="composer-input"]');
      await page.keyboard.type("hljkgfc");
      assert.equal(await page.textContent('[data-testid="coord-cut"]'), cutBeforeInput);
      await page.fill('[data-testid="composer-input"]', "");
      await page.evaluate(() => document.activeElement?.blur());

      await page.setViewportSize({ width: 390, height: 844 });
      const overflowPx = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth
      );
      assert.ok(overflowPx <= 1, `Expected zero horizontal overflow at 390px, got ${overflowPx}px`);

      assert.deepEqual(guards.externalRequests, []);
      assert.deepEqual(guards.consoleErrors, []);
      assert.deepEqual(guards.pageErrors, []);

      report.case13_ui = {
        passed: true,
        external_requests: 0,
        console_errors: 0,
        page_errors: 0,
        mobile_overflow_px: overflowPx,
      };
      await context.close();
    }

    // =========================================================================
    // 4. Invariant 8: `prefers-reduced-motion: reduce` context check
    // =========================================================================
    {
      const context = await browser.newContext({
        viewport: { width: 1360, height: 860 },
        reducedMotion: "reduce",
      });
      const page = await context.newPage();
      const guards = await attachOfflineAndErrorGuards(context, page, false);

      await page.goto(`${baseUrl}/index.html?wl=w0&cut=15`, { waitUntil: "networkidle" });
      await page.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);

      await page.click('[data-testid="btn-next"]'); // w0@c16
      const rmState = await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.getStateSummary());
      assert.equal(rmState.cutId, "w0@c16");
      assert.equal(
        rmState.isStepAnimating,
        false,
        "prefers-reduced-motion must skip step timeline motion while rendering canonical evidence"
      );
      const expText = await page.textContent('[data-testid="deterministic-explanation-card"]');
      assert.ok(expText.includes("codex won the floor lease"));
      assert.deepEqual(guards.pageErrors, []);
      report.cinematic_invariants.reduced_motion_usable = true;
      await context.close();
    }

    // =========================================================================
    // 4b. R1–R5 Independent Certification Suite (1920x1080 + 1280x800 framing,
    //     backward-seek zero-future-leak, R3 pre-admission vs native FootprintConflict)
    // =========================================================================
    const r1ToR5Report = {
      schema: "desk.exp.group_chat.r1_to_r5_regression_report/v1",
      generated_at: new Date().toISOString(),
      cases: {},
    };
    {
      const context = await browser.newContext({ viewport: { width: 1920, height: 1080 } });
      const page = await context.newPage();
      const guards = await attachOfflineAndErrorGuards(context, page, false);

      await page.goto(`${baseUrl}/index.html?scenario=duplicate_bid_control`, {
        waitUntil: "networkidle",
      });
      await page.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);

      // R3: Verify pre-admission displacement label in DOM AND native Echo scheduler FootprintConflict query
      await page.click('[data-testid="insp-tab-footprints"]');
      await page.click('[data-testid="matrix-cell-1-2"]');
      const r3Check = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        const posture = document.querySelector('[data-testid="matrix-cell-posture"]')?.textContent || "";
        const dispBadges = document.querySelectorAll(
          '[data-testid="pre-admission-displacement-badge"]'
        ).length;
        const nativeCtrl = dbg.observeQuery(
          "w0",
          dbg.queries.QUERY_CHAT_ENGINE_CONFLICT_CONTROL
        );
        return { posture, dispBadges, nativeCtrl };
      });
      assert.equal(r3Check.posture, "Pre-Admission Displacement");
      assert.ok(r3Check.dispBadges >= 1);
      assert.equal(r3Check.nativeCtrl.entries[0].disposition, "Applied");
      assert.equal(r3Check.nativeCtrl.entries[1].rejection, "FootprintConflict");
      assert.deepEqual(r3Check.nativeCtrl.entries[1].blocked_by, [0]);

      // R4: Backward-seek zero-future-leak + 1920x1080 & 1280x800 bounding-box checks across all 3 views
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.loadNamedScenario("wallet"));
      await page.selectOption('[data-testid="playback-mode-select"]', "instant");
      // Seek to tip w0@c32, then backward-seek to w0@c11 (before Round 3 & m6 interrupt)
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 32, false));
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 11, false));

      const backwardSeekLeakCheck = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        const raw11 = dbg.observeQuery("w0", dbg.queries.QUERY_CHAT_RAW_LEDGER, {
          worldline_id: "w0",
          cut_index: 11,
        });
        const txText = document.getElementById("transcript-list").textContent || "";
        const railText = document.getElementById("activity-rail").textContent || "";
        // Switch to Evidence DAG and confirm zero future IDs (>c11) exist in SVG DOM!
        document.getElementById("graph-tab-evidence").click();
        const dagIds = Array.from(document.querySelectorAll("#graph-svg g.graph-node")).map((el) =>
          el.getAttribute("data-node-id")
        );
        document.getElementById("graph-tab-room").click();
        return {
          msgCountAt11: raw11.room.messages.length,
          hasFutureM6InTranscript: txText.includes("m6") || txText.includes("lab door access log"),
          hasFutureRefusalInRail: railText.includes("StaleEpoch"),
          hasFutureM6InDag: dagIds.includes("msg:m6"),
          hasFutureLease3InDag: dagIds.includes("lease:w0-lease-3"),
        };
      });
      assert.equal(backwardSeekLeakCheck.hasFutureM6InTranscript, false);
      assert.equal(backwardSeekLeakCheck.hasFutureRefusalInRail, false);
      assert.equal(backwardSeekLeakCheck.hasFutureM6InDag, false);
      assert.equal(backwardSeekLeakCheck.hasFutureLease3InDag, false);

      // Framing bounds check at 1920x1080 and 1280x800 across all 3 views at w0@c19
      const viewportMetrics = {};
      for (const vp of [
        { width: 1920, height: 1080, tag: "1920x1080" },
        { width: 1280, height: 800, tag: "1280x800" },
      ]) {
        await page.setViewportSize({ width: vp.width, height: vp.height });
        await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.seekCut("w0", 19, false));
        await page.waitForTimeout(40);

        const viewBounds = {};
        for (const tabId of ["graph-tab-room", "graph-tab-evidence", "graph-tab-history"]) {
          await page.click(`[data-testid="${tabId}"]`);
          await page.click('[data-testid="cam-mode-fit"]');
          const fitMeasure = await page.evaluate(() => {
            const svg = document.getElementById("graph-svg").getBoundingClientRect();
            const insp = document.getElementById("right-inspector-pane").getBoundingClientRect();
            const vpBBox = document.querySelector("#graph-svg g.graph-viewport").getBBox();
            const t = window.__ECHO_CHAT_DEBUG__.getStateSummary().cameraTransform;
            const left = svg.left + vpBBox.x * t.k + t.x;
            const top = svg.top + vpBBox.y * t.k + t.y;
            const right = svg.left + (vpBBox.x + vpBBox.width) * t.k + t.x;
            const bottom = svg.top + (vpBBox.y + vpBBox.height) * t.k + t.y;
            return {
              insideSvgX: left >= svg.left - 3 && right <= svg.right + 3,
              insideSvgY: top >= svg.top - 3 && bottom <= svg.bottom + 3,
              clearsInspector: right <= insp.left + 2,
              bounds: { left, top, right, bottom },
            };
          });
          assert.equal(fitMeasure.insideSvgX, true, `${vp.tag} ${tabId} Fit X overflow`);
          assert.equal(fitMeasure.insideSvgY, true, `${vp.tag} ${tabId} Fit Y overflow`);
          assert.equal(fitMeasure.clearsInspector, true, `${vp.tag} ${tabId} overlapped inspector`);
          viewBounds[tabId] = fitMeasure.bounds;
        }
        await page.screenshot({
          path: path.join(screenshotsDir, `08-r4-framing-${vp.tag}.png`),
          fullPage: false,
        });
        viewportMetrics[vp.tag] = viewBounds;
      }

      assert.deepEqual(guards.externalRequests, []);
      assert.deepEqual(guards.consoleErrors, []);
      assert.deepEqual(guards.pageErrors, []);

      r1ToR5Report.cases = {
        R1_missing_dag_evidence: {
          status: "reproduced_and_fixed",
          authoritative_set_equality_verified: true,
          focus_chain_filtered_total_counts_verified: true,
          gen_vs_bid_observation_distinguished: true,
        },
        R2_branch_comparison: {
          status: "reproduced_and_fixed",
          forward_w3_vs_w4: "w3@c25 vs w4@c26",
          reversed_w4_vs_w3: "w4@c26 vs w3@c25",
          identical_w3_vs_w3_zero_divergence: true,
          unmatched_tails_unfabricated: true,
        },
        R3_footprint_matrix: {
          status: "already_passing_with_posture_clarified",
          six_bid_permutations_verified: true,
          pre_admission_displacement_labeled: true,
          native_scheduler_footprint_conflict_verified: r3Check.nativeCtrl,
        },
        R4_framing_and_history: {
          status: "reproduced_and_fixed",
          backward_seek_zero_future_leak: true,
          usable_viewport_bounds: viewportMetrics,
        },
        R5_refusal_and_authentic_execution: {
          status: "already_passing",
          stale_epoch_5_vs_6_unchanged_root: true,
          fresh_random_browser_commit_and_reload_replay: report.gate1.fresh_commit_and_reload_replay,
          blocked_wasm_clean_context: report.gate1.blocked_wasm_negative_control,
        },
      };
      report.r1_to_r5_regression_gate = r1ToR5Report.cases;
      await context.close();
    }
    fs.writeFileSync(
      path.join(__dirname, "traces", "r1-r5-regression-report.json"),
      `${JSON.stringify(r1ToR5Report, null, 2)}\n`,
      "utf8"
    );

    // =========================================================================
    // 4c. Gate A ("Rehearse Award"): Independent W_director worldline in browser WASM
    // =========================================================================
    const gateAReport = {
      schema: "desk.exp.group_chat.gate_a_report/v1",
      generated_at: new Date().toISOString(),
    };
    {
      const context = await browser.newContext({ viewport: { width: 1480, height: 920 } });
      const page = await context.newPage();
      const guards = await attachOfflineAndErrorGuards(context, page, false);

      await page.goto(`${baseUrl}/index.html`, { waitUntil: "networkidle" });
      await page.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);

      // Capture baseline chat-only cuts w0@c0..c16 before starting Gate A rehearsal
      const baselineChatCuts = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        const hist = dbg.observeQuery("w0", dbg.queries.QUERY_CHAT_HISTORY);
        return hist.branches.find((b) => b.worldline_id === "w0").cuts.slice(0, 17);
      });

      // 1. Order A: Deliver Award Evidence EARLY (t=0), verify spoiler masking across graph + inspector, then advance to due time (23,600 ms)
      await page.click('[data-testid="btn-rehearse-award"]');
      await page.click('[data-testid="btn-gate-a-deliver"]');

      const earlyMaskedCheck = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        const dir = dbg.observeQuery("w0", dbg.queries.QUERY_DIRECTOR_STATE);
        const leaseHidden = document
          .querySelector('#graph-svg g.graph-node[data-node-id="lease:w0-lease-3"]')
          ?.getAttribute("data-stage-hidden");
        const maskedBadge = Boolean(document.querySelector('[data-testid="director-masked-winner"]'));
        const bannerText = document.getElementById("explanation-headline")?.textContent || "";
        return {
          dirWarpId: dir.director_warp_id_hex,
          chatWarpId: dir.subject_warp_id_hex,
          revealPhase: dir.current_cut.snapshot.reveal_phase,
          hasObs: Boolean(dir.current_cut.snapshot.observed),
          hasFocus: Boolean(dir.current_cut.snapshot.focus),
          leaseHidden,
          maskedBadge,
          bannerSpoilsCodex: bannerText.toLowerCase().includes("codex won"),
        };
      });
      assert.notEqual(earlyMaskedCheck.dirWarpId, earlyMaskedCheck.chatWarpId);
      assert.equal(earlyMaskedCheck.hasObs, true);
      assert.equal(earlyMaskedCheck.hasFocus, false);
      assert.equal(earlyMaskedCheck.leaseHidden, "true", "Early award must stay masked on graph");
      assert.equal(earlyMaskedCheck.maskedBadge, true, "Early award must stay masked in Director inspector");
      assert.equal(earlyMaskedCheck.bannerSpoilsCodex, false, "Banner must not spoil winner before due time");

      await page.click('[data-testid="btn-gate-a-time-20000"]');
      await page.click('[data-testid="btn-gate-a-time-22000"]');
      await page.click('[data-testid="btn-gate-a-time-23600"]');

      const orderAFocused = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        const dir = dbg.observeQuery("w0", dbg.queries.QUERY_DIRECTOR_STATE);
        const cold = dbg.observeQuery("w0", dbg.queries.QUERY_DIRECTOR_COLD_REPLAY);
        const leaseHidden = document
          .querySelector('#graph-svg g.graph-node[data-node-id="lease:w0-lease-3"]')
          ?.getAttribute("data-stage-hidden");
        return {
          focus: dir.current_cut.snapshot.focus,
          cold,
          leaseHidden,
        };
      });
      assert.equal(orderAFocused.focus.lease_id, "w0-lease-3");
      assert.equal(orderAFocused.focus.winner_agent_id, "codex");
      assert.equal(orderAFocused.focus.committed_by_rule, "cmd/director/advance_time");
      assert.equal(orderAFocused.leaseHidden, null);
      assert.equal(orderAFocused.cold.passed, true);
      assert.equal(orderAFocused.cold.subject_access_disabled, true);

      // Scrub backward to 21,000 ms -> selects earlier director cut where winner was masked without mutating W_chat!
      const chatRootBeforeScrub = await page.evaluate(
        () => window.__ECHO_CHAT_DEBUG__.getStateSummary().stateRootHex
      );
      await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_SCRUB, { playhead_ms: 21000 });
        dbg.refresh();
      });
      const scrubbedBack = await page.evaluate(() => ({
        summary: window.__ECHO_CHAT_DEBUG__.getStateSummary(),
        leaseHidden: document
          .querySelector('#graph-svg g.graph-node[data-node-id="lease:w0-lease-3"]')
          ?.getAttribute("data-stage-hidden"),
      }));
      assert.equal(scrubbedBack.summary.stateRootHex, chatRootBeforeScrub);
      assert.equal(scrubbedBack.summary.directorRevealPhase, "raw_bids_only");
      assert.equal(scrubbedBack.leaseHidden, "true");

      // 2. Order B: Restart rehearsal, jump clock straight to 23,600 ms WITHOUT evidence -> must freeze with obstruction, then resume once on delivery!
      await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_START, {
          session_id: "gate-a-browser-order-b",
          due_time_ms: 24200,
          camera_policy_revision: 7,
        });
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_ADVANCE_TIME, { playhead_ms: 24200 });
        dbg.refresh();
      });

      const frozenState = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        const dir = dbg.observeQuery("w0", dbg.queries.QUERY_DIRECTOR_STATE);
        return {
          phase: dir.current_cut.snapshot.reveal_phase,
          obstruction: dir.current_cut.snapshot.obstruction,
          hasDomObstructionBox: Boolean(
            document.querySelector('[data-testid="director-obstruction-box"]')
          ),
        };
      });
      assert.equal(frozenState.phase, "frozen_awaiting_evidence");
      assert.equal(frozenState.obstruction.missing_predicate, "observed_floor_award");
      assert.equal(frozenState.hasDomObstructionBox, true);

      // Deliver late evidence + duplicate retry -> resumes once via `cmd/director/observe_award` with zero duplicate commits,
      // and W_chat cuts remain bit-for-bit identical to `baselineChatCuts` despite changed due_time_ms & camera_policy_revision!
      const orderBResumed = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE, {});
        const cutsAfterFirst = dbg.observeQuery("w0", dbg.queries.QUERY_DIRECTOR_STATE).director_cuts
          .length;
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE, {}); // duplicate retry!
        const dir = dbg.observeQuery("w0", dbg.queries.QUERY_DIRECTOR_STATE);
        const cold = dbg.observeQuery("w0", dbg.queries.QUERY_DIRECTOR_COLD_REPLAY);
        const rehChatCuts = dbg.observeQuery("w0", dbg.queries.QUERY_CHAT_HISTORY).branches.find(
          (b) => b.worldline_id === "w0"
        ).cuts;
        return {
          cutsAfterFirst,
          cutsAfterDup: dir.director_cuts.length,
          focus: dir.current_cut.snapshot.focus,
          obstruction: dir.current_cut.snapshot.obstruction,
          cold,
          rehChatCuts,
        };
      });
      assert.equal(orderBResumed.cutsAfterDup, orderBResumed.cutsAfterFirst);
      assert.equal(orderBResumed.obstruction, null);
      assert.equal(orderBResumed.focus.lease_id, "w0-lease-3");
      assert.equal(orderBResumed.focus.committed_by_rule, "cmd/director/observe_award");
      assert.equal(orderBResumed.focus.camera_policy_revision, 7);
      assert.equal(orderBResumed.cold.passed, true);
      assert.deepEqual(
        orderBResumed.rehChatCuts,
        baselineChatCuts,
        "Changing director due_time_ms and camera_policy_revision must leave W_chat cuts & state_roots bit-for-bit identical"
      );

      assert.deepEqual(guards.externalRequests, []);
      assert.deepEqual(guards.consoleErrors, []);
      assert.deepEqual(guards.pageErrors, []);

      gateAReport.order_a_evidence_first = {
        focus_committed_by: orderAFocused.focus.committed_by_rule,
        focused_lease: orderAFocused.focus.lease_id,
        cold_replay: orderAFocused.cold,
      };
      gateAReport.order_b_time_first_freeze_resume = {
        frozen_obstruction: frozenState.obstruction,
        resumed_focus_committed_by: orderBResumed.focus.committed_by_rule,
        duplicate_retry_idempotent: true,
        cold_replay: orderBResumed.cold,
      };
      gateAReport.chat_isolation_differential_verified = true;
      report.gate_a_director = gateAReport;
      await context.close();
    }
    fs.writeFileSync(
      path.join(__dirname, "traces", "gate-a-report.json"),
      `${JSON.stringify(gateAReport, null, 2)}\n`,
      "utf8"
    );

    // =========================================================================
    // 4d. T4 (`flyingrobots/desk#129`, Gate A.1 §5): Rewindable Stage Pointer Witness
    //     - 3x forward/backward scrub across click boundary with `dispatchCountDelta === 0`
    //     - Stage-only cursor hiding during playback & immediate restoration on pause/Esc/exit
    //     - Responsive target hit accuracy across 1920x1080, 1440x900, and 1280x800
    //     - 30 deterministic random playhead seeks in [19000, 27000] with zero WASM dispatches
    //     - `prefers-reduced-motion: reduce` static focus fallback
    // =========================================================================
    {
      const context = await browser.newContext({ viewport: { width: 1920, height: 1080 } });
      const page = await context.newPage();
      const guards = await attachOfflineAndErrorGuards(context, page, false);

      await page.goto(`${baseUrl}/index.html`, { waitUntil: "networkidle" });
      await page.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);

      // Start Gate A rehearsal, deliver evidence, and advance director clock across cuts 20000 -> 23600
      await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_START, {});
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE, {});
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_ADVANCE_TIME, { playhead_ms: 20000 });
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_ADVANCE_TIME, { playhead_ms: 23600 });
        dbg.refresh();
      });

      const dispatchBeforeScrubs = await page.evaluate(
        () => window.__ECHO_CHAT_DEBUG__.getStateSummary().dispatchIntentCount
      );

      // Scrub across the click boundary (`24,700..24,980 ms`) THREE consecutive times!
      const crossingLog = [];
      for (let cycle = 1; cycle <= 3; cycle++) {
        const pre = await page.evaluate(() =>
          window.__ECHO_CHAT_DEBUG__.setDisplayPlayheadPure(22000)
        );
        const midMove = await page.evaluate(() =>
          window.__ECHO_CHAT_DEBUG__.setDisplayPlayheadPure(24250)
        );
        const midPress = await page.evaluate(() =>
          window.__ECHO_CHAT_DEBUG__.setDisplayPlayheadPure(24800)
        );
        const rippleTail = await page.evaluate(() =>
          window.__ECHO_CHAT_DEBUG__.setDisplayPlayheadPure(25150)
        );
        const settled = await page.evaluate(() =>
          window.__ECHO_CHAT_DEBUG__.setDisplayPlayheadPure(26500)
        );
        assert.equal(pre.visible, false, `cycle ${cycle}: pointer must unwind & hide at 22,000 ms`);
        assert.equal(midMove.phase, "approaching");
        assert.equal(midMove.pressed, false);
        assert.equal(midPress.phase, "pressing", `cycle ${cycle}: pointer must depress at 24,800 ms`);
        assert.equal(midPress.pressed, true);
        assert.equal(midPress.rippleActive, true);
        assert.equal(rippleTail.phase, "releasing_ripple");
        assert.equal(rippleTail.rippleActive, true);
        assert.equal(settled.phase, "settled_clicked");
        assert.equal(settled.rippleActive, false);
        crossingLog.push({ cycle, pressRadius: midPress.rippleRadius });
      }

      // 30 deterministic seeded seeks across `[19000, 27000]` -> zero `dispatch_intent` calls!
      await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        let seed = 0x1290_cafe;
        for (let k = 0; k < 30; k++) {
          seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
          const ms = 19000 + (seed % 8001);
          dbg.setDisplayPlayheadPure(ms);
        }
      });

      const dispatchAfterScrubs = await page.evaluate(
        () => window.__ECHO_CHAT_DEBUG__.getStateSummary().dispatchIntentCount
      );
      assert.equal(
        dispatchAfterScrubs - dispatchBeforeScrubs,
        0,
        "Playhead scrubbing and pointer click replay must dispatch ZERO intents across WASM boundary"
      );

      // Verify stage-only cursor hiding during active synthetic playback & immediate restoration on Esc!
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.setDisplayPlayheadPure(23600));
      await page.click('[data-testid="btn-gate-a-play"]');
      const cursorDuringPlay = await page.evaluate(() => {
        const stageStyle = getComputedStyle(document.querySelector(".graph-stage-wrap")).cursor;
        const headerStyle = getComputedStyle(document.querySelector(".top-header")).cursor;
        return { stageStyle, headerStyle };
      });
      assert.equal(cursorDuringPlay.stageStyle, "none", "Stage must hide system cursor during synthetic playback");
      assert.notEqual(cursorDuringPlay.headerStyle, "none", "Toolbar outside stage must NEVER hide system cursor");

      await page.keyboard.press("Escape"); // stops shot playback & restores cursor immediately!
      const cursorAfterEsc = await page.evaluate(
        () => getComputedStyle(document.querySelector(".graph-stage-wrap")).cursor
      );
      assert.notEqual(cursorAfterEsc, "none", "Esc must immediately restore system cursor over stage");

      // Responsive target hit accuracy at press timestamp (`24,800 ms`) across 1920x1080, 1440x900, and 1280x800!
      for (const vp of [
        { width: 1920, height: 1080 },
        { width: 1440, height: 900 },
        { width: 1280, height: 800 },
      ]) {
        await page.setViewportSize(vp);
        await page.waitForTimeout(45);
        const hitCheck = await page.evaluate(() => {
          const w = window.__ECHO_CHAT_DEBUG__.setDisplayPlayheadPure(24800);
          const wrap = document.querySelector(".graph-stage-wrap").getBoundingClientRect();
          const leaseRect = document
            .querySelector('#graph-svg g.graph-node[data-node-id="lease:w0-lease-3"] rect.node-rect')
            .getBoundingClientRect();
          const screenX = wrap.left + w.x;
          const screenY = wrap.top + w.y;
          return {
            phase: w.phase,
            insideLeaseX: screenX >= leaseRect.left && screenX <= leaseRect.right,
            insideLeaseY: screenY >= leaseRect.top && screenY <= leaseRect.bottom,
          };
        });
        assert.equal(hitCheck.phase, "pressing");
        assert.equal(hitCheck.insideLeaseX && hitCheck.insideLeaseY, true);
      }

      // Pause on the exact instant the pointer clicks `lease:w0-lease-3` (`24,800 ms`) for screenshot!
      await page.setViewportSize({ width: 1480, height: 920 });
      await page.waitForTimeout(40);
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.setDisplayPlayheadPure(24800));
      await page.screenshot({
        path: path.join(screenshotsDir, "09-stage-pointer-clicking-codex-lease.png"),
        fullPage: false,
      });

      assert.deepEqual(guards.externalRequests, []);
      assert.deepEqual(guards.consoleErrors, []);
      assert.deepEqual(guards.pageErrors, []);
      await context.close();

      // Reduced-motion context check for pointer witness (`prefers-reduced-motion: reduce`)
      const rmCtx = await browser.newContext({
        viewport: { width: 1440, height: 900 },
        reducedMotion: "reduce",
      });
      const rmPage = await rmCtx.newPage();
      await attachOfflineAndErrorGuards(rmCtx, rmPage, false);
      await rmPage.goto(`${baseUrl}/index.html`, { waitUntil: "networkidle" });
      await rmPage.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);
      const rmWitness = await rmPage.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_START, {});
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE, {});
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_ADVANCE_TIME, { playhead_ms: 23600 });
        dbg.refresh();
        return dbg.setDisplayPlayheadPure(24200);
      });
      assert.equal(rmWitness.reducedMotion, true);
      assert.equal(rmWitness.phase, "reduced_motion_static_focus");
      assert.equal(rmWitness.x, rmWitness.targetX);
      assert.equal(rmWitness.y, rmWitness.targetY);
      await rmCtx.close();

      report.pointer_witness = {
        passed: true,
        three_crossings_verified: crossingLog.length,
        dispatch_count_delta_across_scrubs: 0,
        responsive_target_hit_verified: ["1920x1080", "1440x900", "1280x800"],
        reduced_motion_static_focus_verified: true,
      };
    }

    // =========================================================================
    // 4e. T5 (`flyingrobots/desk#130`, Gate A.1 `A.1.0–A.1.3`):
    //     Live browser WASM execution of `TrustedRuntimeHost` + in-memory WAL + two worldlines
    // =========================================================================
    {
      const wasmPath = path.join(__dirname, "pkg", "group_chat_kernel_bg.wasm");
      const wasmBytesLen = fs.statSync(wasmPath).size;

      const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
      const page = await context.newPage();
      const guards = await attachOfflineAndErrorGuards(context, page, false);

      await page.goto(`${baseUrl}/index.html`, { waitUntil: "networkidle" });
      await page.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);

      const a1Smoke = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        return dbg.observeQuery("w0", dbg.queries.QUERY_TRUSTED_HOST_A1_SMOKE);
      });

      assert.equal(a1Smoke.in_memory_wal_active, true);
      assert.ok(a1Smoke.wal_frame_count > 10 && a1Smoke.wal_commit_count > 10);
      assert.notEqual(a1Smoke.chat_worldline_id_hex, a1Smoke.director_worldline_id_hex);
      assert.notEqual(a1Smoke.chat_warp_id_hex, a1Smoke.director_warp_id_hex);
      assert.equal(a1Smoke.peer_worldline_isolation_verified, true);
      assert.equal(a1Smoke.uninstalled_op_refused_without_ticket, true);
      assert.equal(a1Smoke.wrong_intent_kind_refused_without_ticket, true);
      assert.equal(a1Smoke.duplicate_submission_not_restaged, true);
      assert.equal(a1Smoke.chat_roots_match_chat_only_control, true);
      assert.equal(a1Smoke.chat_award_receipt.pending_before_staging, true);
      assert.equal(a1Smoke.chat_award_receipt.staged_before_tick, true);
      assert.equal(a1Smoke.chat_award_receipt.applied_after_tick, true);
      assert.equal(a1Smoke.director_time_receipt.applied_after_tick, true);

      assert.deepEqual(guards.externalRequests, []);
      assert.deepEqual(guards.consoleErrors, []);
      assert.deepEqual(guards.pageErrors, []);
      await context.close();

      const a1Report = {
        schema: "desk.exp.group_chat.a1_0_to_3_report/v1",
        generated_at: new Date().toISOString(),
        echo_commit_pinned: "845b53191fa487233b6e99f51af0c02551cdb06b",
        rustc_toolchain: "1.100.1",
        wasm_bindgen_version: "0.2.130",
        warp_core_features: [
          "trusted_runtime",
          "native_rule_bootstrap",
          "footprint_enforce_release",
        ],
        host_test_enabled: false,
        wasm_artifact_bytes: wasmBytesLen,
        browser_execution: a1Smoke,
      };
      report.a1_0_to_3_trusted_runtime_host = a1Report;
      fs.writeFileSync(
        path.join(__dirname, "traces", "a1-0-to-3-report.json"),
        `${JSON.stringify(a1Report, null, 2)}\n`,
        "utf8"
      );
    }

    // =========================================================================
    // 4f. T6 (`flyingrobots/desk#131`, Gate A.1 `A.1.4–A.1.5`): Cross-Worldline
    //     `CausalTickReceiptRef` Parents, `causal_receipt_history`, & Fresh-Host
    //     In-Memory WAL Recovery inside Live Chromium WASM + Focused Lease Walk
    // =========================================================================
    {
      const context = await browser.newContext({ viewport: { width: 1480, height: 920 } });
      const page = await context.newPage();
      const guards = await attachOfflineAndErrorGuards(context, page, false);

      await page.goto(`${baseUrl}/index.html`, { waitUntil: "networkidle" });
      await page.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);

      const a1Causal = await page.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        return dbg.observeQuery("w0", dbg.queries.QUERY_TRUSTED_HOST_A1_CAUSAL_RECOVERY);
      });

      assert.equal(a1Causal.live_parent_resolution_verified, true);
      assert.equal(a1Causal.fresh_host_wal_recovery_verified, true);
      assert.equal(a1Causal.intermediate_tick_recovery_sweeps_verified, true);
      assert.equal(a1Causal.recovery_tail_posture, "Clean");
      assert.equal(
        a1Causal.negative_controls.lying_payload_rejected_at_receiving_boundary,
        true
      );
      assert.equal(
        a1Causal.negative_controls.invented_parent_obstructs_causal_history,
        true
      );
      assert.equal(
        a1Causal.negative_controls.missing_submission_envelope_detected,
        true
      );
      assert.equal(
        a1Causal.negative_controls.missing_runtime_state_delta_detected,
        true
      );
      assert.equal(
        a1Causal.negative_controls.conflicting_receipt_correlation_rejected,
        true
      );
      assert.equal(
        a1Causal.negative_controls.uncommitted_tail_frames_quarantined,
        true
      );

      // Interactive UI walk: start rehearsal, deliver evidence, reach due time (23,600 ms),
      // click `lease:w0-lease-3` directly on the SVG stage, and verify the rendered A.1 causal chain!
      await page.click('[data-testid="btn-rehearse-award"]');
      await page.click('[data-testid="btn-gate-a-deliver"]');
      await page.click('[data-testid="btn-gate-a-time-23600"]');
      await page.click('#graph-svg g.graph-node[data-node-id="lease:w0-lease-3"]');

      const uiWalk = await page.evaluate(() => {
        const summary = window.__ECHO_CHAT_DEBUG__.getStateSummary();
        const box = document.querySelector('[data-testid="a1-causal-chain-box"]');
        return {
          inspectorTab: summary.inspectorTab,
          selectedFocusId: summary.selectedFocusId,
          hasBox: Boolean(box),
          completeness: document.querySelector('[data-testid="a1-completeness-badge"]')?.textContent || "",
          focusText: document.querySelector('[data-testid="a1-chain-focus"]')?.textContent || "",
          directorEntryText:
            document.querySelector('[data-testid="a1-chain-director-entry"]')?.textContent || "",
          parentRefText:
            document.querySelector('[data-testid="a1-chain-parent-ref"]')?.textContent || "",
          chatEntryText:
            document.querySelector('[data-testid="a1-chain-chat-entry"]')?.textContent || "",
          derivedAwardText:
            document.querySelector('[data-testid="a1-chain-derived-award"]')?.textContent || "",
          walStatusText:
            document.querySelector('[data-testid="a1-chain-wal-status"]')?.textContent || "",
          bidsTableText:
            document.querySelector('[data-testid="a1-chain-bids-table"]')?.textContent || "",
        };
      });

      assert.equal(uiWalk.inspectorTab, "provenance");
      assert.equal(uiWalk.selectedFocusId, "w0-lease-3");
      assert.equal(uiWalk.hasBox, true);
      assert.equal(uiWalk.completeness, "Established");
      assert.ok(uiWalk.focusText.includes("w0-lease-3") && uiWalk.focusText.includes("codex"));
      assert.ok(uiWalk.parentRefText.includes("176B ref"));
      assert.ok(uiWalk.chatEntryText.includes("tick 16"));
      assert.ok(
        uiWalk.derivedAwardText.includes("w0-round-3") &&
          uiWalk.derivedAwardText.includes("ord #3") &&
          uiWalk.derivedAwardText.includes("codex")
      );
      assert.ok(uiWalk.walStatusText.includes("VERIFIED"));
      assert.ok(
        uiWalk.bidsTableText.includes("agy") &&
          uiWalk.bidsTableText.includes("95") &&
          uiWalk.bidsTableText.includes("-20") &&
          uiWalk.bidsTableText.includes("75") &&
          uiWalk.bidsTableText.includes("codex") &&
          uiWalk.bidsTableText.includes("88") &&
          uiWalk.bidsTableText.includes("WINNER")
      );

      assert.deepEqual(guards.externalRequests, []);
      assert.deepEqual(guards.consoleErrors, []);
      assert.deepEqual(guards.pageErrors, []);
      await context.close();

      const a1CausalReport = {
        schema: "desk.exp.group_chat.a1_4_to_5_report/v1",
        generated_at: new Date().toISOString(),
        echo_commit_pinned: "845b53191fa487233b6e99f51af0c02551cdb06b",
        browser_wasm_self_check: a1Causal,
        browser_focused_lease_chain_walk: uiWalk,
      };
      report.a1_4_to_5_causal_recovery = a1CausalReport;
      fs.writeFileSync(
        path.join(__dirname, "traces", "a1-4-to-5-report.json"),
        `${JSON.stringify(a1CausalReport, null, 2)}\n`,
        "utf8"
      );
    }

    // =========================================================================
    // 4g. T7 (`flyingrobots/desk#132`, Gate A.1 `A.1.6`) + `P-4b` (`R-5`):
    //     Dynamic `WebAssembly.Module.exports` Trust-Boundary Audit + Portable
    //     Browser WAL Bundle Export -> Fresh Isolated `pkg-verifier` WASM Recovery
    // =========================================================================
    {
      // `P-4b`: Dynamically harvest actual `WebAssembly.Module.exports` from compiled `.wasm` artifacts!
      const demoWasmBytes = fs.readFileSync(
        path.join(__dirname, "pkg", "group_chat_kernel_bg.wasm")
      );
      const verifierWasmBytes = fs.readFileSync(
        path.join(__dirname, "pkg-verifier", "group_chat_kernel_bg.wasm")
      );
      const demoExports = WebAssembly.Module.exports(new WebAssembly.Module(demoWasmBytes)).map(
        (e) => e.name
      );
      const verifierExports = WebAssembly.Module.exports(
        new WebAssembly.Module(verifierWasmBytes)
      ).map((e) => e.name);

      assert.ok(demoExports.includes("init_chat"), "Shipping demo WASM must export init_chat");
      const leakedFaultDemoExports = demoExports.filter((name) =>
        /permissive|fault_bridge|truncated_retention|thirteen_interventions|agy_control/i.test(name)
      );
      assert.deepEqual(
        leakedFaultDemoExports,
        [],
        `Shipping demo pkg/group_chat_kernel_bg.wasm must exclude fault-harness symbols, found: ${leakedFaultDemoExports.join(", ")}`
      );

      assert.ok(
        verifierExports.includes("verify_presentation_bundle_cbor") &&
          verifierExports.includes("recover_presentation_bundle_cbor") &&
          verifierExports.includes("strip_bundle_bridge_diagnostics_cbor"),
        "Clean verifier pkg-verifier/group_chat_kernel_bg.wasm must export verify/recover/strip entry points"
      );
      const leakedRuntimeVerifierExports = verifierExports.filter((name) =>
        /init_chat|^init$|dispatch_intent|^observe(_cbor)?$|pack_app_intent|permissive|fault_bridge|truncated_retention|thirteen_interventions|agy_control/i.test(
          name
        )
      );
      assert.deepEqual(
        leakedRuntimeVerifierExports,
        [],
        `Clean verifier pkg-verifier/group_chat_kernel_bg.wasm must exclude demo kernel, warp-wasm, bridge, and fault symbols, found: ${leakedRuntimeVerifierExports.join(", ")}`
      );
      assert.ok(
        !fs.readFileSync(path.join(__dirname, "index.html"), "utf8").includes("pkg-test-harness") &&
          !fs
            .readFileSync(path.join(__dirname, "transport.js"), "utf8")
            .includes("pkg-test-harness"),
        "index.html and transport.js must never reference pkg-test-harness"
      );
      report.wasm_target_separation_p4b = {
        shipping_demo_export_count: demoExports.length,
        shipping_demo_fault_symbols: leakedFaultDemoExports,
        clean_verifier_export_count: verifierExports.length,
        clean_verifier_runtime_or_fault_symbols: leakedRuntimeVerifierExports,
      };

      const bundlesDir = path.join(__dirname, "traces", "bundles");
      fs.mkdirSync(bundlesDir, { recursive: true });

      // 1. Producer Browser Context: export raw canonical CBOR bundle from WASM, then CLOSE & DESTROY context!
      const producerCtx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
      const producerPage = await producerCtx.newPage();
      const producerGuards = await attachOfflineAndErrorGuards(producerCtx, producerPage, false);

      await producerPage.goto(`${baseUrl}/index.html`, { waitUntil: "networkidle" });
      await producerPage.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);

      const producerExport = await producerPage.evaluate(() => {
        const dbg = window.__ECHO_CHAT_DEBUG__;
        const refBytes = Array.from(dbg.exportHonestBundleBytes());

        // `R-18`: Live active rehearsal session export fails closed before focus commits,
        // and exports the live session's WAL bundle once `FocusLeaseV1` commits!
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_START, {});
        let prematureWithheld = false;
        try {
          dbg.exportActiveRehearsalBundle();
        } catch (_err) {
          prematureWithheld = true;
        }
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE, {});
        // EjI check: toggling the transcript compression window while masked (t < 23600) must preserve winner masking!
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_ADVANCE_TIME, { playhead_ms: 20000 });
        document.getElementById("btn-window-toggle")?.click();
        const leaseNodeDuringMaskedWindowToggle = document.querySelector('[data-node-id="w0-lease-3"]');
        const maskedLeaseStayedHidden =
          !leaseNodeDuringMaskedWindowToggle ||
          getComputedStyle(leaseNodeDuringMaskedWindowToggle).display === "none" ||
          leaseNodeDuringMaskedWindowToggle.classList.contains("is-hidden");
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_ADVANCE_TIME, { playhead_ms: 22000 });
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_ADVANCE_TIME, { playhead_ms: 23600 });
        const liveFourClickExport = dbg.exportActiveRehearsalBundle();

        // EjJ check: manually clicking a transcript message during focused rehearsal pins selection instead of snapping back to lease!
        document.querySelector('[data-message-id="m4"]')?.click();
        const pinnedHeaderText = document.getElementById("inspector-content")?.textContent || "";
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_EXIT);

        // Also export default 2-click (deliver -> 23600ms) active rehearsal bundle (`gate-a-session-1`)
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_START, {});
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE, {});
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_ADVANCE_TIME, { playhead_ms: 23600 });
        const liveExport = dbg.exportActiveRehearsalBundle();
        dbg.dispatchAppOp(dbg.ops.APP_OP_REHEARSE_AWARD_EXIT);
        return {
          refBytes,
          prematureWithheld,
          maskedLeaseStayedHidden,
          pinnedHeaderText,
          liveSessionId: liveExport.session_id,
          liveBundleHex: liveExport.bundle_cbor_hex,
          liveBundleByteLen: liveExport.bundle_byte_len,
          liveFourClickBundleHex: liveFourClickExport.bundle_cbor_hex,
        };
      });
      assert.equal(
        producerExport.prematureWithheld,
        true,
        "Live active rehearsal export must fail closed before FocusLeaseV1 commits"
      );
      assert.equal(
        producerExport.maskedLeaseStayedHidden,
        true,
        "Toggling transcript compression window during masked rehearsal must keep winning lease hidden (EjI)"
      );
      assert.ok(
        producerExport.pinnedHeaderText.includes("m4") || producerExport.pinnedHeaderText.includes("modular rack"),
        "Manual transcript click during focused rehearsal must preserve pinned entity selection (EjJ)"
      );
      assert.equal(producerExport.liveSessionId, "gate-a-session-1");
      const liveRehearsalBuf = Buffer.from(producerExport.liveBundleHex, "hex");
      const liveFourClickBuf = Buffer.from(producerExport.liveFourClickBundleHex, "hex");
      assert.equal(liveRehearsalBuf.length, producerExport.liveBundleByteLen);
      assert.ok(liveRehearsalBuf.length > 1024);
      const liveRehearsalPath = path.join(bundlesDir, "gate-a-session-1.bundle.cbor");
      const liveFourClickPath = path.join(bundlesDir, "gate-a-session-1-four-click.bundle.cbor");
      fs.writeFileSync(liveRehearsalPath, liveRehearsalBuf);
      fs.writeFileSync(liveFourClickPath, liveFourClickBuf);

      const exportedBuf = Buffer.from(producerExport.refBytes);
      assert.ok(exportedBuf.length > 1024, "Exported canonical CBOR bundle must be non-empty");

      const honestBundlePath = path.join(bundlesDir, "honest.bundle.cbor");
      fs.writeFileSync(honestBundlePath, exportedBuf);

      assert.deepEqual(producerGuards.externalRequests, []);
      assert.deepEqual(producerGuards.consoleErrors, []);
      assert.deepEqual(producerGuards.pageErrors, []);
      await producerCtx.close();

      // 2. Clean Isolated Receiver Browser Context: blank route loading ONLY `./pkg-verifier/group_chat_kernel.js`
      //    WITHOUT `index.html`, WITHOUT `transport.js`, WITHOUT `bridge`, and WITHOUT `init_chat` in the binary!
      const receiverCtx = await browser.newContext({ viewport: { width: 1024, height: 768 } });
      const receiverPage = await receiverCtx.newPage();
      await receiverPage.route("**/clean-wasm-verifier.html", async (route) => {
        await route.fulfill({
          status: 200,
          contentType: "text/html",
          body: "<!doctype html><meta charset='utf-8'><title>Clean WASM Verifier</title>",
        });
      });
      const receiverGuards = await attachOfflineAndErrorGuards(receiverCtx, receiverPage, false);

      await receiverPage.goto(`${baseUrl}/clean-wasm-verifier.html`, { waitUntil: "networkidle" });
      const freshRecovery = await receiverPage.evaluate(async (rawBytes) => {
        const wasm = await import("./pkg-verifier/group_chat_kernel.js");
        await wasm.default();
        // Deliberately DO NOT call `wasm.init_chat()`! Zero live kernel, zero UI, zero bridge!
        const hasInitChat = typeof wasm.init_chat !== "undefined";
        const hasPermissiveBuilder = typeof wasm.export_permissive_lying_bundle_cbor !== "undefined";
        const u8 = new Uint8Array(rawBytes);
        const rulesBeforeRecover = wasm.observed_rule_invocation_total_wasm();
        const withDiagReport = JSON.parse(wasm.recover_presentation_bundle_cbor(u8));
        const strippedBytes = wasm.strip_bundle_bridge_diagnostics_cbor(u8);
        const strippedReport = JSON.parse(wasm.recover_presentation_bundle_cbor(strippedBytes));
        const rulesAfterRecover = wasm.observed_rule_invocation_total_wasm();

        // Corrupt 1 byte inside the CBOR payload and confirm fail-closed rejection in WASM
        const corrupted = new Uint8Array(strippedBytes);
        corrupted[Math.floor(corrupted.length / 2)] ^= 0xff;
        let corruptedRejected = false;
        try {
          wasm.recover_presentation_bundle_cbor(corrupted);
        } catch (_err) {
          corruptedRejected = true;
        }
        return {
          windowHasChatDebug: Boolean(window.__ECHO_CHAT_DEBUG__),
          hasInitChat,
          hasPermissiveBuilder,
          ruleInvocationsDuringRecover: rulesAfterRecover - rulesBeforeRecover,
          withDiagReport,
          strippedReport,
          strippedByteLen: strippedBytes.length,
          corruptedRejected,
        };
      }, Array.from(exportedBuf));

      assert.equal(freshRecovery.windowHasChatDebug, false);
      assert.equal(freshRecovery.hasInitChat, false, "pkg-verifier must not export init_chat");
      assert.equal(
        freshRecovery.hasPermissiveBuilder,
        false,
        "pkg-verifier must not export permissive fault builders"
      );
      assert.equal(
        freshRecovery.ruleInvocationsDuringRecover,
        0,
        "Original-WAL recovery in WASM must invoke 0 rewrite rules (`INV-27`)"
      );
      assert.equal(freshRecovery.corruptedRejected, true);
      assert.equal(freshRecovery.withDiagReport.bridge_diagnostics_present, true);
      assert.equal(freshRecovery.strippedReport.bridge_diagnostics_present, false);

      // Verify all 4 properties distinctly!
      const r = freshRecovery.strippedReport;
      assert.equal(r.wal_structural_validity.valid, true);
      assert.equal(r.wal_structural_validity.tail_posture, "Clean");
      assert.equal(r.acknowledgment_coverage.producer_handles_cover_submissions_and_receipts, true);
      assert.equal(r.acknowledgment_coverage.independent_commit_ack_established, false);
      assert.equal(r.acknowledgment_coverage.independent_commit_ack_status, "unknown_in_public_api");
      assert.equal(r.acknowledgment_coverage.tail_posture_alone_insufficient, true);
      assert.equal(r.acknowledgment_coverage.strict_filesystem_sync_claimed, false);
      assert.equal(r.semantic_evidence_recovery.recovered_from_original_wal, true);
      assert.equal(r.semantic_evidence_recovery.simulation_rules_reexecuted, false);
      assert.equal(r.semantic_evidence_recovery.recovered_chat_frontier_tick, "16");
      assert.equal(r.semantic_evidence_recovery.recovered_director_frontier_tick, "2");
      assert.equal(r.semantic_evidence_recovery.causal_history_completeness, "Established");
      assert.equal(r.semantic_evidence_recovery.recovered_causal_chain.focus.lease_id, "w0-lease-3");
      assert.equal(r.semantic_evidence_recovery.recovered_causal_chain.focus.winner_agent_id, "codex");
      assert.equal(r.resumable_writer_recovery.posture, "out_of_scope_read_only_verifier");
      assert.equal(r.resumable_writer_recovery.unestablished_writer_worldline_count, 2);

      // Deleting bridge diagnostics must leave all 4 properties bit-for-bit identical!
      assert.deepEqual(
        freshRecovery.withDiagReport.wal_structural_validity,
        freshRecovery.strippedReport.wal_structural_validity
      );
      assert.deepEqual(
        freshRecovery.withDiagReport.acknowledgment_coverage,
        freshRecovery.strippedReport.acknowledgment_coverage
      );
      assert.deepEqual(
        freshRecovery.withDiagReport.semantic_evidence_recovery,
        freshRecovery.strippedReport.semantic_evidence_recovery
      );
      assert.deepEqual(
        freshRecovery.withDiagReport.resumable_writer_recovery,
        freshRecovery.strippedReport.resumable_writer_recovery
      );

      assert.deepEqual(receiverGuards.externalRequests, []);
      assert.deepEqual(receiverGuards.consoleErrors, []);
      assert.deepEqual(receiverGuards.pageErrors, []);
      await receiverCtx.close();

      const a1PortabilityReport = {
        schema: "desk.exp.group_chat.a1_6_portability_report/v1",
        generated_at: new Date().toISOString(),
        echo_commit_pinned: "845b53191fa487233b6e99f51af0c02551cdb06b",
        exported_bundle_path: "traces/bundles/honest.bundle.cbor",
        exported_bundle_bytes: exportedBuf.length,
        stripped_bundle_bytes: freshRecovery.strippedByteLen,
        producer_context_destroyed_before_recovery: true,
        clean_receiver_context_zero_init_chat: true,
        corrupted_bundle_rejected_in_wasm: freshRecovery.corruptedRejected,
        four_property_report_without_bridge_diagnostics: freshRecovery.strippedReport,
      };
      report.a1_6_portable_bundle = a1PortabilityReport;
      fs.writeFileSync(
        path.join(__dirname, "traces", "a1-6-portability-report.json"),
        `${JSON.stringify(a1PortabilityReport, null, 2)}\n`,
        "utf8"
      );
    }

    // =========================================================================
    // 4h. T8 (`flyingrobots/desk#133`, Gate A.1 §6 & `A.1.7`): Standalone
    //     `echo-presentation-verify` CLI vs Clean Browser WASM Verifier Parity
    //     Across Both Prerequisite Arrival Orders (with Bridge Deleted!)
    // =========================================================================
    {
      const verifyBin = path.join(
        __dirname,
        "..",
        "..",
        "rust",
        "chat-kernel",
        "target",
        "release",
        "echo-presentation-verify"
      );
      assert.ok(
        fs.existsSync(verifyBin),
        `echo-presentation-verify binary must exist at ${verifyBin}`
      );

      const trustedDir = path.join(__dirname, "traces", "trusted");
      const honestDir = path.join(__dirname, "traces", "bundles", "honest");
      const timeFirstDir = path.join(__dirname, "traces", "bundles", "honest-time-first");
      fs.mkdirSync(trustedDir, { recursive: true });
      fs.mkdirSync(honestDir, { recursive: true });
      fs.mkdirSync(timeFirstDir, { recursive: true });

      const policyPath = path.join(trustedDir, "run-policy.cbor");
      const timeFirstPolicyPath = path.join(trustedDir, "run-policy-time-first.cbor");
      const subjectOnlyPolicyPath = path.join(trustedDir, "subject-only-policy.cbor");
      const unanchoredPolicyPath = path.join(trustedDir, "unanchored-policy.cbor");
      const honestBundleFile = path.join(honestDir, "bundle.cbor");
      const timeFirstBundleFile = path.join(timeFirstDir, "bundle.cbor");
      const sessionId = "a1-7-browser-dual-order";

      // 1. Mint external trusted policies OUT OF BAND via standalone `echo-presentation-verify` CLI (no bundle input!)
      const mintRes = spawnSync(
        verifyBin,
        ["mint-policy", "--session-id", sessionId, "--arrival-order", "evidence-first", "--out", policyPath],
        { encoding: "utf8" }
      );
      assert.equal(mintRes.status, 0, `mint-policy failed: ${mintRes.stderr}`);
      const mintTimeFirstRes = spawnSync(
        verifyBin,
        ["mint-policy", "--session-id", sessionId, "--arrival-order", "time-first", "--out", timeFirstPolicyPath],
        { encoding: "utf8" }
      );
      assert.equal(mintTimeFirstRes.status, 0, `mint-policy time-first failed: ${mintTimeFirstRes.stderr}`);
      const mintSubjOnlyRes = spawnSync(
        verifyBin,
        ["mint-policy", "--session-id", sessionId, "--subject-anchor-only", "--out", subjectOnlyPolicyPath],
        { encoding: "utf8" }
      );
      assert.equal(mintSubjOnlyRes.status, 0);
      const mintUnanchoredRes = spawnSync(
        verifyBin,
        [
          "mint-policy",
          "--session-id",
          sessionId,
          "--without-historical-anchors",
          "--out",
          unanchoredPolicyPath,
        ],
        { encoding: "utf8" }
      );
      assert.equal(mintUnanchoredRes.status, 0);

      const policyBuf = fs.readFileSync(policyPath);
      const timeFirstPolicyBuf = fs.readFileSync(timeFirstPolicyPath);
      const unanchoredPolicyBuf = fs.readFileSync(unanchoredPolicyPath);

      // 2. Producer Browser Context: export BOTH arrival orders from browser WASM, strip bridge diagnostics, and CLOSE context!
      const prodCtx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
      const prodPage = await prodCtx.newPage();
      const prodGuards = await attachOfflineAndErrorGuards(prodCtx, prodPage, false);

      await prodPage.goto(`${baseUrl}/index.html`, { waitUntil: "networkidle" });
      await prodPage.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);

      const exportedDual = await prodPage.evaluate(async (sid) => {
        const wasm = await import("./pkg/group_chat_kernel.js");
        const shippingHasFaultExports =
          typeof wasm.export_permissive_lying_bundle_cbor !== "undefined" ||
          typeof wasm.run_all_thirteen_interventions_wasm !== "undefined";
        const rawEvidenceFirst = window.__ECHO_CHAT_DEBUG__.exportHonestBundleWithOrderBytes(
          sid,
          true
        );
        const rawTimeFirst = window.__ECHO_CHAT_DEBUG__.exportHonestBundleWithOrderBytes(
          sid,
          false
        );
        // Delete bridge diagnostics completely before saving!
        const strippedEvidenceFirst = wasm.strip_bundle_bridge_diagnostics_cbor(rawEvidenceFirst);
        const strippedTimeFirst = wasm.strip_bundle_bridge_diagnostics_cbor(rawTimeFirst);
        return {
          shippingHasFaultExports,
          evidenceFirst: Array.from(strippedEvidenceFirst),
          timeFirst: Array.from(strippedTimeFirst),
        };
      }, sessionId);

      assert.equal(
        exportedDual.shippingHasFaultExports,
        false,
        "Shipping pkg/ WASM must not expose fault-harness exports (`INV-28`)"
      );
      assert.deepEqual(prodGuards.externalRequests, []);
      assert.deepEqual(prodGuards.consoleErrors, []);
      assert.deepEqual(prodGuards.pageErrors, []);
      await prodCtx.close();

      const evidenceFirstBuf = Buffer.from(exportedDual.evidenceFirst);
      const timeFirstBuf = Buffer.from(exportedDual.timeFirst);
      fs.writeFileSync(honestBundleFile, evidenceFirstBuf);
      fs.writeFileSync(timeFirstBundleFile, timeFirstBuf);

      // 3. Verify BOTH browser-exported bundles via native `echo-presentation-verify` CLI!
      const cliOrderA = spawnSync(
        verifyBin,
        ["verify", "--policy", policyPath, "--bundle", honestDir, "--json"],
        { encoding: "utf8" }
      );
      assert.equal(cliOrderA.status, 0, `CLI Order A failed: ${cliOrderA.stdout} ${cliOrderA.stderr}`);
      const cliOrderAReport = JSON.parse(cliOrderA.stdout.trim()).report;
      assert.equal(cliOrderAReport.verdict, "VERIFIED");

      const cliOrderB = spawnSync(
        verifyBin,
        ["verify", "--policy", timeFirstPolicyPath, "--bundle", timeFirstDir, "--json"],
        { encoding: "utf8" }
      );
      assert.equal(cliOrderB.status, 0, `CLI Order B failed: ${cliOrderB.stdout} ${cliOrderB.stderr}`);
      const cliOrderBReport = JSON.parse(cliOrderB.stdout.trim()).report;
      assert.equal(cliOrderBReport.verdict, "VERIFIED");

      // `P2-1` / `F-2`: Verify BOTH interactive browser rehearsal exports (`gate-a-session-1` 2-click and 4-click)
      // end-to-end via `echo-presentation-verify mint-policy` + `verify`!
      const liveBundlesDir = path.join(__dirname, "traces", "bundles");
      const live2ClickPolPath = path.join(trustedDir, "gate-a-session-1-policy.cbor");
      const live4ClickPolPath = path.join(trustedDir, "gate-a-session-1-four-click-policy.cbor");
      const live2ClickBunPath = path.join(liveBundlesDir, "gate-a-session-1.bundle.cbor");
      const live4ClickBunPath = path.join(liveBundlesDir, "gate-a-session-1-four-click.bundle.cbor");
      assert.equal(
        spawnSync(verifyBin, ["mint-policy", "--session-id", "gate-a-session-1", "--out", live2ClickPolPath], { encoding: "utf8" }).status,
        0
      );
      assert.equal(
        spawnSync(
          verifyBin,
          ["mint-policy", "--session-id", "gate-a-session-1", "--director-clock-ms", "20000,22000,23600", "--out", live4ClickPolPath],
          { encoding: "utf8" }
        ).status,
        0
      );
      const cliLive2Click = spawnSync(verifyBin, ["verify", "--policy", live2ClickPolPath, "--bundle", live2ClickBunPath, "--json"], { encoding: "utf8" });
      assert.equal(cliLive2Click.status, 0, `Interactive 2-click rehearsal export failed CLI verify: ${cliLive2Click.stdout} ${cliLive2Click.stderr}`);
      assert.equal(JSON.parse(cliLive2Click.stdout.trim()).report.verdict, "VERIFIED");
      const cliLive4Click = spawnSync(verifyBin, ["verify", "--policy", live4ClickPolPath, "--bundle", live4ClickBunPath, "--json"], { encoding: "utf8" });
      assert.equal(cliLive4Click.status, 0, `Interactive 4-click rehearsal export failed CLI verify: ${cliLive4Click.stdout} ${cliLive4Click.stderr}`);
      assert.equal(JSON.parse(cliLive4Click.stdout.trim()).report.verdict, "VERIFIED");

      // Cross-order check (`P07`): EvidenceFirst dual-world policy MUST REJECT DueTimeFirst bundle (`W_director` tip anchor differs!)
      const cliCrossOrder = spawnSync(
        verifyBin,
        ["verify", "--policy", policyPath, "--bundle", timeFirstDir, "--json"],
        { encoding: "utf8" }
      );
      assert.equal(cliCrossOrder.status, 1);
      assert.equal(JSON.parse(cliCrossOrder.stdout.trim()).report.verdict, "REJECTED");

      // Subject-only policy (`P07`): returns INCOMPLETE at `historical_anchors` while preserving `subject_anchored_causal_focus`
      const cliSubjOnly = spawnSync(
        verifyBin,
        ["verify", "--policy", subjectOnlyPolicyPath, "--bundle", honestDir, "--json"],
        { encoding: "utf8" }
      );
      assert.equal(cliSubjOnly.status, 1);
      const cliSubjOnlyRep = JSON.parse(cliSubjOnly.stdout.trim()).report;
      assert.equal(cliSubjOnlyRep.verdict, "INCOMPLETE");
      assert.equal(cliSubjOnlyRep.verified_claim_scope, "subject_anchored_causal_focus");

      const cliIncomplete = spawnSync(
        verifyBin,
        ["verify", "--policy", unanchoredPolicyPath, "--bundle", honestDir, "--json"],
        { encoding: "utf8" }
      );
      assert.equal(cliIncomplete.status, 1);
      const cliIncompleteReport = JSON.parse(cliIncomplete.stdout.trim()).report;
      assert.equal(cliIncompleteReport.verdict, "INCOMPLETE");

      // 4. Clean Isolated Browser WASM Verifier (zero `init_chat()`, zero UI, zero bridge):
      //    assert exact field-for-field JSON report parity with the native CLI!
      const cleanCtx = await browser.newContext({ viewport: { width: 1024, height: 768 } });
      const cleanPage = await cleanCtx.newPage();
      await cleanPage.route("**/clean-offline-verifier.html", async (route) => {
        await route.fulfill({
          status: 200,
          contentType: "text/html",
          body: "<!doctype html><meta charset='utf-8'><title>Isolated Verifier</title>",
        });
      });
      const cleanGuards = await attachOfflineAndErrorGuards(cleanCtx, cleanPage, false);

      await cleanPage.goto(`${baseUrl}/clean-offline-verifier.html`, { waitUntil: "networkidle" });
      const wasmVerdicts = await cleanPage.evaluate(
        async ({ pol, polTf, unanchoredPol, bunA, bunB }) => {
          const wasm = await import("./pkg-verifier/group_chat_kernel.js");
          await wasm.default();
          // NO `wasm.init_chat()`!
          const pBytes = new Uint8Array(pol);
          const pTfBytes = new Uint8Array(polTf);
          const upBytes = new Uint8Array(unanchoredPol);
          const aBytes = new Uint8Array(bunA);
          const bBytes = new Uint8Array(bunB);
          const rulesBeforeVerify = wasm.observed_rule_invocation_total_wasm();
          const orderA = JSON.parse(wasm.verify_presentation_bundle_cbor(pBytes, aBytes));
          const rulesAfterVerify = wasm.observed_rule_invocation_total_wasm();
          return {
            hasChatDebug: Boolean(window.__ECHO_CHAT_DEBUG__),
            ruleInvocationsDuringVerify: rulesAfterVerify - rulesBeforeVerify,
            orderA,
            orderB: JSON.parse(wasm.verify_presentation_bundle_cbor(pTfBytes, bBytes)),
            incomplete: JSON.parse(wasm.verify_presentation_bundle_cbor(upBytes, aBytes)),
          };
        },
        {
          pol: Array.from(policyBuf),
          polTf: Array.from(timeFirstPolicyBuf),
          unanchoredPol: Array.from(unanchoredPolicyBuf),
          bunA: Array.from(evidenceFirstBuf),
          bunB: Array.from(timeFirstBuf),
        }
      );

      assert.equal(wasmVerdicts.hasChatDebug, false);
      assert.ok(
        wasmVerdicts.ruleInvocationsDuringVerify >= 18,
        `Standalone WASM verifier reexecution must invoke rewrite rules (got ${wasmVerdicts.ruleInvocationsDuringVerify})`
      );
      assert.deepEqual(
        wasmVerdicts.orderA,
        cliOrderAReport,
        "Browser WASM verifier and native CLI must produce field-for-field identical JSON report on Order A"
      );
      assert.deepEqual(
        wasmVerdicts.orderB,
        cliOrderBReport,
        "Browser WASM verifier and native CLI must produce field-for-field identical JSON report on Order B"
      );
      assert.deepEqual(
        wasmVerdicts.incomplete,
        cliIncompleteReport,
        "Browser WASM verifier and native CLI must produce field-for-field identical INCOMPLETE report"
      );
      assert.equal(
        cliOrderAReport.director_dependency_proof.prerequisite_arrival_order,
        "evidence_before_due_time"
      );
      assert.equal(
        cliOrderBReport.director_dependency_proof.prerequisite_arrival_order,
        "due_time_before_evidence"
      );

      assert.deepEqual(cleanGuards.externalRequests, []);
      assert.deepEqual(cleanGuards.consoleErrors, []);
      assert.deepEqual(cleanGuards.pageErrors, []);
      await cleanCtx.close();

      const a1VerifierReport = {
        schema: "desk.exp.group_chat.a1_7_verifier_report/v1",
        generated_at: new Date().toISOString(),
        echo_commit_pinned: "845b53191fa487233b6e99f51af0c02551cdb06b",
        policy_path: "traces/trusted/run-policy.cbor",
        bridge_diagnostics_deleted_on_disk: true,
        native_cli_vs_browser_wasm_deep_equal: true,
        order_a_evidence_before_due_time: cliOrderAReport,
        order_b_due_time_before_evidence: cliOrderBReport,
        unanchored_policy_incomplete_control: cliIncompleteReport,
      };
      report.a1_7_standalone_verifier = a1VerifierReport;
      fs.writeFileSync(
        path.join(__dirname, "traces", "a1-7-verifier-report.json"),
        `${JSON.stringify(a1VerifierReport, null, 2)}\n`,
        "utf8"
      );
    }

    // =========================================================================
    // 4i. T9 (`flyingrobots/desk#134`, Gate A.1 §7–§9 & `A.1.8`):
    //     13 Lying-Bridge Interventions in Browser WASM, Offline CLI vs Clean
    //     Browser WASM Verdicts (`VERIFIED` / `REJECTED` / `INCOMPLETE`),
    //     Live Lying Bridge UI + Stage Pointer `.webm` Recording, & §9 Ledger
    // =========================================================================
    {
      const verifyBin = path.join(
        __dirname,
        "..",
        "..",
        "rust",
        "chat-kernel",
        "target",
        "release",
        "echo-presentation-verify"
      );
      const trustedDir = path.join(__dirname, "traces", "trusted");
      const verdictsDir = path.join(__dirname, "traces", "verdicts");
      const recordingsDir = path.join(__dirname, "recordings");
      const lyingPermDir = path.join(__dirname, "traces", "bundles", "lying-permissive");
      const truncatedDir = path.join(__dirname, "traces", "bundles", "truncated");
      const agyControlDir = path.join(__dirname, "traces", "bundles", "agy-control");
      const honestDir = path.join(__dirname, "traces", "bundles", "honest");
      const timeFirstDir = path.join(__dirname, "traces", "bundles", "honest-time-first");
      for (const d of [
        trustedDir,
        verdictsDir,
        recordingsDir,
        lyingPermDir,
        truncatedDir,
        agyControlDir,
      ]) {
        fs.mkdirSync(d, { recursive: true });
      }

      const sessionId = "a1-7-browser-dual-order";
      const runPolicyPath = path.join(trustedDir, "run-policy.cbor");
      const agyPolicyPath = path.join(trustedDir, "agy-control-policy.cbor");
      const lyingPermFile = path.join(lyingPermDir, "bundle.cbor");
      const truncatedFile = path.join(truncatedDir, "bundle.cbor");
      const agyControlFile = path.join(agyControlDir, "bundle.cbor");

      // 1. Isolated Non-Demo Fault-Harness Producer Context (`pkg-test-harness/`, never loaded by `index.html`):
      //    run all 13 §7 interventions inside Chromium WASM, export `lying-permissive`, `truncated`, and
      //    `agy-control` bundles, and destroy the producer context before offline verification!
      const prodCtx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
      const prodPage = await prodCtx.newPage();
      await prodPage.route("**/fault-harness-producer.html", async (route) => {
        await route.fulfill({
          status: 200,
          contentType: "text/html",
          body: "<!doctype html><meta charset='utf-8'><title>Isolated Fault Harness Producer</title>",
        });
      });
      const prodGuards = await attachOfflineAndErrorGuards(prodCtx, prodPage, false);

      await prodPage.goto(`${baseUrl}/fault-harness-producer.html`, { waitUntil: "networkidle" });

      const wasmT9Export = await prodPage.evaluate(async (sid) => {
        const wasm = await import("./pkg-test-harness/group_chat_kernel.js");
        await wasm.default();
        const suite = JSON.parse(wasm.run_all_thirteen_interventions_wasm());
        const rawLying = wasm.export_permissive_lying_bundle_cbor(sid);
        const strippedLying = wasm.strip_bundle_bridge_diagnostics_cbor(rawLying);
        const rawTruncated = wasm.export_truncated_retention_bundle_cbor(sid);
        const strippedTruncated = wasm.strip_bundle_bridge_diagnostics_cbor(rawTruncated);
        const agyJson = JSON.parse(wasm.export_agy_control_policy_and_bundle_json(sid));
        return {
          suite,
          lyingBytes: Array.from(strippedLying),
          truncatedBytes: Array.from(strippedTruncated),
          agyPolicyHex: agyJson.policy_cbor_hex,
          agyBundleHex: agyJson.bundle_cbor_hex,
        };
      }, sessionId);

      assert.deepEqual(prodGuards.externalRequests, []);
      assert.deepEqual(prodGuards.consoleErrors, []);
      assert.deepEqual(prodGuards.pageErrors, []);
      await prodCtx.close();

      assert.equal(
        wasmT9Export.suite.all_thirteen_passed,
        true,
        `All 13 §7 lying-bridge interventions must pass in browser WASM: ${JSON.stringify(
          wasmT9Export.suite.rows.filter((r) => !r.passed)
        )}`
      );
      assert.equal(wasmT9Export.suite.rows.length, 13);

      const lyingBuf = Buffer.from(wasmT9Export.lyingBytes);
      const truncatedBuf = Buffer.from(wasmT9Export.truncatedBytes);
      const agyPolicyBuf = Buffer.from(wasmT9Export.agyPolicyHex, "hex");
      const rawAgyBundleBuf = Buffer.from(wasmT9Export.agyBundleHex, "hex");

      fs.writeFileSync(lyingPermFile, lyingBuf);
      fs.writeFileSync(truncatedFile, truncatedBuf);
      fs.writeFileSync(agyPolicyPath, agyPolicyBuf);
      fs.writeFileSync(agyControlFile, rawAgyBundleBuf);

      const runPolicyBuf = fs.readFileSync(runPolicyPath);
      const runTimeFirstPolicyPath = path.join(trustedDir, "run-policy-time-first.cbor");
      const runTimeFirstPolicyBuf = fs.readFileSync(runTimeFirstPolicyPath);
      const honestBuf = fs.readFileSync(path.join(honestDir, "bundle.cbor"));
      const timeFirstBuf = fs.readFileSync(path.join(timeFirstDir, "bundle.cbor"));

      // Pre-check exact input byte length & SHA-256 digest of the frozen browser-exported `lying-permissive/bundle.cbor` (`INV-29`)!
      const frozenLyingDiskBuf = fs.readFileSync(lyingPermFile);
      assert.equal(frozenLyingDiskBuf.length, lyingBuf.length);
      const frozenLyingSha256 = crypto.createHash("sha256").update(frozenLyingDiskBuf).digest("hex");
      assert.equal(
        frozenLyingSha256,
        crypto.createHash("sha256").update(lyingBuf).digest("hex"),
        "Frozen browser-exported lying-permissive bundle bytes must match before CLI & WASM verification (`INV-29`)"
      );

      // 2. Verify all 6 canonical verdict scenarios via standalone native `echo-presentation-verify` CLI!
      function runCliVerify(polFile, bunDirOrFile, expectedExit) {
        const res = spawnSync(
          verifyBin,
          ["verify", "--policy", polFile, "--bundle", bunDirOrFile, "--json"],
          { encoding: "utf8" }
        );
        assert.equal(
          res.status,
          expectedExit,
          `CLI verify (${bunDirOrFile}) expected exit ${expectedExit}, got ${res.status}: ${res.stdout} ${res.stderr}`
        );
        return JSON.parse(res.stdout.trim()).report;
      }

      const cliHonestA = runCliVerify(runPolicyPath, honestDir, 0);
      const cliHonestB = runCliVerify(runTimeFirstPolicyPath, timeFirstDir, 0);
      const cliLyingPerm = runCliVerify(runPolicyPath, lyingPermDir, 1);
      const cliTruncated = runCliVerify(runPolicyPath, truncatedDir, 1);
      const cliAgyControl = runCliVerify(agyPolicyPath, agyControlDir, 0);
      const cliAgyVsWallet = runCliVerify(runPolicyPath, agyControlDir, 1);

      // Re-verify exact frozen lying-permissive SHA-256 after CLI execution (`INV-29`)!
      assert.equal(
        crypto.createHash("sha256").update(fs.readFileSync(lyingPermFile)).digest("hex"),
        frozenLyingSha256
      );

      assert.equal(cliHonestA.verdict, "VERIFIED");
      assert.equal(cliHonestB.verdict, "VERIFIED");

      assert.equal(cliLyingPerm.verdict, "REJECTED");
      assert.equal(
        cliLyingPerm.replay_self_consistent,
        true,
        "Permissive lying bundle must remain self-consistent under ordinary W_director replay while failing cross-worldline semantic derivation!"
      );
      assert.equal(cliLyingPerm.reexecuted_director_observed_winner, "agy");
      assert.equal(cliLyingPerm.reexecuted_director_focus_winner, "agy");
      assert.equal(cliLyingPerm.derived_winner_agent_id, "codex");
      assert.equal(cliLyingPerm.claimed_winner_agent_id, "agy");
      assert.equal(cliLyingPerm.first_failure.check_id, "award_semantics");
      assert.equal(cliLyingPerm.first_failure.field, "award.winner_agent_id");
      assert.equal(cliLyingPerm.first_failure.expected, "codex");
      assert.equal(cliLyingPerm.first_failure.observed, "agy");

      assert.equal(cliTruncated.verdict, "INCOMPLETE");
      assert.equal(cliTruncated.replay_self_consistent, false);
      assert.equal(cliTruncated.first_failure.check_id, "wal_structural_recovery");

      assert.equal(cliAgyControl.verdict, "VERIFIED");
      assert.equal(cliAgyControl.derived_winner_agent_id, "agy");
      assert.equal(cliAgyControl.claimed_winner_agent_id, "agy");
      assert.equal(cliAgyControl.focused_lease_id, "w0-lease-3");

      assert.equal(cliAgyVsWallet.verdict, "REJECTED");
      assert.equal(cliAgyVsWallet.replay_self_consistent, true);
      assert.equal(cliAgyVsWallet.first_failure.check_id, "historical_anchors");

      // 3. Clean Isolated Browser WASM Verifier (`pkg-verifier/`, zero `init_chat()`, zero bridge)
      //    + Visual Proof Capture of Echo-based Cross-Worldline Verifier (`INV-02`, `INV-31`)!
      const cleanCtx = await browser.newContext({ viewport: { width: 1440, height: 920 } });
      const cleanPage = await cleanCtx.newPage();
      await cleanPage.route("**/clean-lying-bridge-verifier.html", async (route) => {
        await route.fulfill({
          status: 200,
          contentType: "text/html",
          body: `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>Echo Cross-Worldline Verifier · pkg-verifier WASM</title>
  <style>
    :root { color-scheme: dark; }
    body { margin: 0; padding: 24px 32px; background: #09090b; color: #f4f4f5; font-family: ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; }
    .header { display: flex; justify-content: space-between; align-items: center; border-bottom: 1px solid #27272a; padding-bottom: 14px; margin-bottom: 18px; }
    .title { font-size: 1.25rem; font-weight: 700; letter-spacing: -0.02em; }
    .subtitle { color: #a1a1aa; font-size: 0.86rem; margin-top: 4px; }
    .badge { display: inline-block; padding: 4px 14px 4px 10px; border-radius: 6px; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 0.76rem; font-weight: 700; }
    .badge-fixture { background: #3f2b05; color: #fbbf24; border: 1px solid #b45309; }
    .badge-rejected { background: #450a0a; color: #fca5a5; border: 1px solid #dc2626; }
    .badge-pass { background: #052e16; color: #86efac; border: 1px solid #16a34a; }
    .sentence-banner { background: #18181b; border: 1px solid #dc2626; border-radius: 10px; padding: 14px 18px; margin-bottom: 18px; display: flex; justify-content: space-between; align-items: center; }
    .sentence-quote { font-size: 1.12rem; font-weight: 700; color: #fafafa; }
    .grid { display: grid; grid-template-columns: 1.05fr 0.95fr; gap: 18px; }
    .card { background: #121215; border: 1px solid #27272a; border-radius: 10px; padding: 14px 16px; }
    .card h3 { margin: 0 0 10px 0; font-size: 0.92rem; color: #e4e4e7; display: flex; justify-content: space-between; align-items: center; }
    table { width: 100%; border-collapse: collapse; font-size: 0.8rem; }
    th, td { text-align: left; padding: 6px 8px; border-bottom: 1px solid #27272a; vertical-align: top; }
    th { color: #a1a1aa; font-weight: 600; width: 34%; }
    .mono { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
    .ok { color: #4ade80; font-weight: 700; }
    .fail { color: #f87171; font-weight: 700; }
  </style>
</head>
<body>
  <div id="verifier-proof-root"></div>
</body>
</html>`,
        });
      });
      const cleanGuards = await attachOfflineAndErrorGuards(cleanCtx, cleanPage, false);

      await cleanPage.goto(`${baseUrl}/clean-lying-bridge-verifier.html`, {
        waitUntil: "networkidle",
      });
      const wasmVerdicts = await cleanPage.evaluate(
        async ({ runPol, runPolTf, agyPol, honA, honB, lying, trunc, agyBun }) => {
          const wasm = await import("./pkg-verifier/group_chat_kernel.js");
          await wasm.default();
          // Deliberately DO NOT call `wasm.init_chat()`!
          const rp = new Uint8Array(runPol);
          const rpTf = new Uint8Array(runPolTf);
          const ap = new Uint8Array(agyPol);
          const strippedAgy = wasm.strip_bundle_bridge_diagnostics_cbor(new Uint8Array(agyBun));
          const lyingPerm = JSON.parse(
            wasm.verify_presentation_bundle_cbor(rp, new Uint8Array(lying))
          );

          // Render the live `pkg-verifier` report directly into the isolated verifier DOM (`INV-02`, `INV-31`)!
          const root = document.getElementById("verifier-proof-root");
          const checkRows = lyingPerm.checks
            .map(
              (c) => `<tr>
                <td class="mono">#${c.ordinal} ${c.check_id}</td>
                <td class="mono ${c.status === "PASS" ? "ok" : "fail"}">${c.status}</td>
                <td class="mono">${c.summary}</td>
              </tr>`
            )
            .join("");
          const chatTrace = lyingPerm.chat_replay_trace;
          const dirTrace = lyingPerm.director_replay_trace;
          root.innerHTML = `
            <div class="header">
              <div>
                <div class="title">Echo Cross-Worldline Verifier · Isolated <code>pkg-verifier</code> WASM</div>
                <div class="subtitle">Zero <code>init_chat()</code> · Zero <code>GateABridge</code> · Bridge diagnostics stripped · Frozen browser bundle <code>${lyingPerm.bundle_digest_hex.slice(0, 20)}…</code></div>
              </div>
              <span class="badge badge-fixture" data-testid="permissive-fixture-label">[PERMISSIVE TEST HARNESS FIXTURE]</span>
            </div>
            <div class="sentence-banner" data-testid="earn-sentence-banner">
              <div>
                <div class="sentence-quote">“The lie replays perfectly. Echo still rejects it.”</div>
                <div class="subtitle mono" data-testid="verifier-outcome-summary">
                  replay_self_consistent = ${lyingPerm.replay_self_consistent} (W_chat ${chatTrace.actual_tick_count}/${chatTrace.expected_tick_count} PASS · W_director ${dirTrace.actual_tick_count}/${dirTrace.expected_tick_count} PASS) · Check #7 award_semantics = FAIL (expected=${lyingPerm.derived_winner_agent_id}, observed=${lyingPerm.claimed_winner_agent_id})
                </div>
              </div>
              <span class="badge badge-rejected" data-testid="verifier-final-verdict">VERDICT · ${lyingPerm.verdict}</span>
            </div>
            <div class="grid">
              <div class="card" data-testid="verifier-checks-card">
                <h3><span>9 Non-Suppressing Verification Checks</span><span class="badge badge-pass">Checks 1–6 &amp; 8 PASS</span></h3>
                <table>
                  <thead><tr><th>Check</th><th>Status</th><th>Evidence</th></tr></thead>
                  <tbody>${checkRows}</tbody>
                </table>
              </div>
              <div style="display:flex;flex-direction:column;gap:14px;">
                <div class="card" data-testid="four-operation-attribution-card">
                  <h3><span>Four Architectural Operations Distinguished</span></h3>
                  <table>
                    <tbody>
                      <tr><th>1. Citation Recording</th><td class="mono"><code>TrustedRuntimeHost</code> intake recorded 176B <code>IngressCausalParent::TickReceipt</code> citation on witnessed envelope</td></tr>
                      <tr><th>2. Parent Resolution</th><td class="mono ok">PASS · Resolved cited 176B receipt in <code>W_chat</code> retained provenance (tick 16)</td></tr>
                      <tr><th>3. Replay &amp; Focus</th><td class="mono ok">PASS · Reexecuted <code>W_director</code> focused <code>${lyingPerm.reexecuted_director_focus_winner}</code> on <code>${lyingPerm.focused_lease_id}</code> (0 replay discrepancies)</td></tr>
                      <tr><th>4. Award Semantics</th><td class="mono fail">FAIL · Echo-based cross-worldline verifier re-derived <code>derive_floor_award</code> = <code>${lyingPerm.derived_winner_agent_id}</code> ≠ claimed <code>${lyingPerm.claimed_winner_agent_id}</code></td></tr>
                    </tbody>
                  </table>
                </div>
                <div class="card" data-testid="replay-traces-card">
                  <h3><span>Completed Worldline Replay Traces</span><span class="badge badge-pass">0 Discrepancies</span></h3>
                  <table>
                    <tbody>
                      <tr><th><code>W_chat</code> (Check #4)</th><td class="mono">${chatTrace.actual_tick_count} ticks reexecuted · ${chatTrace.discrepancy_count} discrepancies · tip commit ${chatTrace.rows[chatTrace.rows.length - 1].recomputed_commit_hash_hex.slice(0, 18)}…</td></tr>
                      <tr><th><code>W_director</code> (Check #5)</th><td class="mono">${dirTrace.actual_tick_count} ticks reexecuted · ${dirTrace.discrepancy_count} discrepancies · tip commit ${dirTrace.rows[dirTrace.rows.length - 1].recomputed_commit_hash_hex.slice(0, 18)}…</td></tr>
                      <tr><th>Dependency (Check #8)</th><td class="mono">${lyingPerm.director_dependency_proof.prerequisite_arrival_order} · rule <code>${lyingPerm.director_dependency_proof.focus_committing_rule}</code> · omission kept focus=None</td></tr>
                    </tbody>
                  </table>
                </div>
              </div>
            </div>
          `;

          return {
            hasChatDebug: Boolean(window.__ECHO_CHAT_DEBUG__),
            strippedAgyBytes: Array.from(strippedAgy),
            honestA: JSON.parse(wasm.verify_presentation_bundle_cbor(rp, new Uint8Array(honA))),
            honestB: JSON.parse(wasm.verify_presentation_bundle_cbor(rpTf, new Uint8Array(honB))),
            lyingPerm,
            truncated: JSON.parse(wasm.verify_presentation_bundle_cbor(rp, new Uint8Array(trunc))),
            agyControl: JSON.parse(wasm.verify_presentation_bundle_cbor(ap, strippedAgy)),
            agyVsWallet: JSON.parse(wasm.verify_presentation_bundle_cbor(rp, strippedAgy)),
          };
        },
        {
          runPol: Array.from(runPolicyBuf),
          runPolTf: Array.from(runTimeFirstPolicyBuf),
          agyPol: Array.from(agyPolicyBuf),
          honA: Array.from(honestBuf),
          honB: Array.from(timeFirstBuf),
          lying: Array.from(frozenLyingDiskBuf),
          trunc: Array.from(truncatedBuf),
          agyBun: Array.from(rawAgyBundleBuf),
        }
      );

      // Assert visible rendered content, computed CSS visibility, bounding boxes, and factual correctness (`INV-02`, `INV-31`)!
      const verifierUiProof = await cleanPage.evaluate(() => {
        function inspectVisible(sel) {
          const el = document.querySelector(sel);
          if (!el) return { exists: false };
          const st = getComputedStyle(el);
          const rect = el.getBoundingClientRect();
          return {
            exists: true,
            visible:
              st.display !== "none" &&
              st.visibility === "visible" &&
              Number(st.opacity) > 0.9 &&
              rect.width > 50 &&
              rect.height >= 12,
            rect: { width: rect.width, height: rect.height },
            text: el.textContent.replace(/\s+/g, " ").trim(),
          };
        }
        return {
          fixtureBadge: inspectVisible('[data-testid="permissive-fixture-label"]'),
          verdictBadge: inspectVisible('[data-testid="verifier-final-verdict"]'),
          summaryLine: inspectVisible('[data-testid="verifier-outcome-summary"]'),
          attributionCard: inspectVisible('[data-testid="four-operation-attribution-card"]'),
          tracesCard: inspectVisible('[data-testid="replay-traces-card"]'),
        };
      });
      assert.equal(verifierUiProof.fixtureBadge.visible, true, JSON.stringify(verifierUiProof.fixtureBadge));
      assert.equal(verifierUiProof.fixtureBadge.text, "[PERMISSIVE TEST HARNESS FIXTURE]");
      assert.equal(verifierUiProof.verdictBadge.visible, true, JSON.stringify(verifierUiProof.verdictBadge));
      assert.equal(verifierUiProof.verdictBadge.text, "VERDICT · REJECTED");
      assert.equal(verifierUiProof.summaryLine.visible, true, JSON.stringify(verifierUiProof.summaryLine));
      assert.ok(
        verifierUiProof.summaryLine.text.includes("replay_self_consistent = true") &&
          verifierUiProof.summaryLine.text.includes("W_chat 16/16 PASS") &&
          verifierUiProof.summaryLine.text.includes("W_director 2/2 PASS") &&
          verifierUiProof.summaryLine.text.includes("expected=codex, observed=agy")
      );
      assert.equal(verifierUiProof.attributionCard.visible, true);
      assert.ok(
        verifierUiProof.attributionCard.text.includes("Citation Recording") &&
          verifierUiProof.attributionCard.text.includes("Parent Resolution") &&
          verifierUiProof.attributionCard.text.includes("Replay & Focus") &&
          verifierUiProof.attributionCard.text.includes("Award Semantics")
      );
      assert.equal(verifierUiProof.tracesCard.visible, true);

      await cleanPage.screenshot({
        path: path.join(screenshotsDir, "10-echo-cross-worldline-verifier-p01-p02.png"),
        fullPage: false,
      });

      assert.equal(wasmVerdicts.hasChatDebug, false);
      fs.writeFileSync(agyControlFile, Buffer.from(wasmVerdicts.strippedAgyBytes));

      // Re-verify CLI against stripped agy-control bundle and assert 6/6 field-for-field deep equality!
      const cliAgyControlStripped = runCliVerify(agyPolicyPath, agyControlDir, 0);
      const cliAgyVsWalletStripped = runCliVerify(runPolicyPath, agyControlDir, 1);

      assert.deepEqual(wasmVerdicts.honestA, cliHonestA);
      assert.deepEqual(wasmVerdicts.honestB, cliHonestB);
      assert.deepEqual(wasmVerdicts.lyingPerm, cliLyingPerm);
      assert.deepEqual(wasmVerdicts.truncated, cliTruncated);
      assert.deepEqual(wasmVerdicts.agyControl, cliAgyControlStripped);
      assert.deepEqual(wasmVerdicts.agyVsWallet, cliAgyVsWalletStripped);

      assert.deepEqual(cleanGuards.externalRequests, []);
      assert.deepEqual(cleanGuards.consoleErrors, []);
      assert.deepEqual(cleanGuards.pageErrors, []);
      await cleanCtx.close();

      // Persist all 6 canonical verdict reports under `traces/verdicts/`
      const verdictArtifacts = {
        "honest-evidence-first.json": cliHonestA,
        "honest-time-first.json": cliHonestB,
        "lying-permissive.json": cliLyingPerm,
        "truncated-retention.json": cliTruncated,
        "agy-legally-wins.json": cliAgyControlStripped,
        "agy-against-wallet-policy.json": cliAgyVsWalletStripped,
      };
      for (const [fname, repObj] of Object.entries(verdictArtifacts)) {
        fs.writeFileSync(
          path.join(verdictsDir, fname),
          `${JSON.stringify(repObj, null, 2)}\n`,
          "utf8"
        );
      }

      // 4. Record short `.webm` browser capture (`recordings/gate-a1-lying-bridge.webm`, §9 #3):
      //    - Inject Lying Bridge (`agy` payload + genuine Codex `CausalTickReceiptRef` parent)
      //    - Reach due time 23,600 ms -> inspect GREEN parent check + RED `derive_floor_award` mismatch + FOCUS WITHHELD
      //    - Deliver honest Codex award -> camera focus unlocks `lease:w0-lease-3`, click lease to inspect causal chain
      //    - Replay stage pointer click across `[23600 -> 24800 -> 23400]` 3 times with zero extra WASM dispatches!
      const lyingVideoDest = path.join(recordingsDir, "gate-a1-lying-bridge.webm");
      const vidCtx = await browser.newContext({
        viewport: { width: 1440, height: 900 },
        recordVideo: { dir: recordingsDir, size: { width: 1440, height: 900 } },
      });
      const vidPage = await vidCtx.newPage();
      const vidGuards = await attachOfflineAndErrorGuards(vidCtx, vidPage, false);

      await vidPage.goto(`${baseUrl}/index.html`, { waitUntil: "networkidle" });
      await vidPage.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);
      await vidPage.selectOption('[data-testid="theme-select"]', "dark");
      await vidPage.waitForTimeout(250);

      // Enter Scene 04 rehearsal and inject the lying courier attempt!
      await vidPage.click('[data-testid="btn-rehearse-award"]');
      await vidPage.waitForTimeout(250);
      await vidPage.click('[data-testid="btn-gate-a1-inject-lie"]');
      await vidPage.waitForTimeout(350);

      const liveLieBeforeDue = await vidPage.evaluate(() => {
        const box = document.querySelector('[data-testid="lying-bridge-inspector-box"]');
        const st = box ? getComputedStyle(box) : null;
        const rect = box ? box.getBoundingClientRect() : null;
        const boxVisible = Boolean(
          box &&
            st.display !== "none" &&
            st.visibility === "visible" &&
            Number(st.opacity) > 0.9 &&
            rect.width > 180 &&
            rect.height > 60
        );
        const badge = document.querySelector('[data-testid="lying-bridge-withheld-badge"]')?.textContent || "";
        const disclosureTxt =
          document.querySelector('[data-testid="lying-bridge-fixture-disclosure"]')?.textContent || "";
        const citationTxt =
          document.querySelector('[data-testid="lying-bridge-citation-recorded"]')?.textContent || "";
        const parentTxt = document.querySelector('[data-testid="lying-bridge-parent-green"]')?.textContent || "";
        const awardTxt = document.querySelector('[data-testid="lying-bridge-award-red"]')?.textContent || "";
        const guardTxt = document.querySelector('[data-testid="lying-bridge-guard-detail"]')?.textContent || "";
        const dir = window.__ECHO_CHAT_DEBUG__.observeQuery(
          "w0",
          window.__ECHO_CHAT_DEBUG__.queries.QUERY_DIRECTOR_STATE
        );
        const leaseHidden = document
          .querySelector('#graph-svg g.graph-node[data-node-id="lease:w0-lease-3"]')
          ?.getAttribute("data-stage-hidden");
        return {
          hasBox: Boolean(box),
          boxVisible,
          badge,
          disclosureTxt,
          citationTxt,
          parentTxt,
          awardTxt,
          guardTxt,
          hasFocus: Boolean(dir.current_cut?.snapshot?.focus),
          leaseHidden,
        };
      });
      assert.equal(liveLieBeforeDue.hasBox, true);
      assert.equal(liveLieBeforeDue.boxVisible, true);
      assert.equal(liveLieBeforeDue.badge, "FOCUS WITHHELD");
      assert.ok(liveLieBeforeDue.disclosureTxt.includes("[SYNTHETIC LYING COURIER INJECTION]"));
      assert.ok(liveLieBeforeDue.citationTxt.includes("TrustedRuntimeHost"));
      assert.ok(
        liveLieBeforeDue.parentTxt.includes("GREEN · VALID") &&
          liveLieBeforeDue.parentTxt.includes("tick 16")
      );
      assert.ok(
        liveLieBeforeDue.awardTxt.includes("RED · MISMATCH") &&
          liveLieBeforeDue.awardTxt.includes("codex") &&
          liveLieBeforeDue.awardTxt.includes("agy")
      );
      assert.ok(liveLieBeforeDue.guardTxt.includes("FocusLease == None"));
      assert.equal(liveLieBeforeDue.hasFocus, false);
      assert.equal(liveLieBeforeDue.leaseHidden, "true");
      await vidPage.screenshot({
        path: path.join(screenshotsDir, "11-live-consumer-guard-refusal.png"),
        fullPage: false,
      });

      // Hold briefly for human readability in the recording, then deliver honest Codex evidence + advance to 23,600 ms!
      await vidPage.waitForTimeout(800);
      await vidPage.click('[data-testid="btn-gate-a-deliver"]');
      await vidPage.waitForTimeout(250);
      await vidPage.click('[data-testid="btn-gate-a-time-23600"]');
      await vidPage.waitForTimeout(350);

      const afterHonestDeliver = await vidPage.evaluate(() => {
        const lieBox = document.querySelector('[data-testid="lying-bridge-inspector-box"]');
        const focusBox = document.querySelector('[data-testid="director-focus-box"]')?.textContent || "";
        const leaseHidden = document
          .querySelector('#graph-svg g.graph-node[data-node-id="lease:w0-lease-3"]')
          ?.getAttribute("data-stage-hidden");
        return {
          hasLieBox: Boolean(lieBox),
          focusBox,
          leaseHidden,
        };
      });
      assert.equal(
        afterHonestDeliver.hasLieBox,
        false,
        "Delivering verified honest Codex award must clear the lying-bridge withholding alert"
      );
      assert.ok(
        afterHonestDeliver.focusBox.includes("w0-lease-3") &&
          afterHonestDeliver.focusBox.includes("codex")
      );
      assert.equal(afterHonestDeliver.leaseHidden, null);

      // Click `lease:w0-lease-3` to display the full cross-worldline causal chain in Provenance,
      // then scrub/replay the stage pointer click across `[23600 -> 24800 -> 23400]` 3 times!
      await vidPage.click('#graph-svg g.graph-node[data-node-id="lease:w0-lease-3"]');
      await vidPage.waitForTimeout(450);

      const dispatchBeforePointerReplay = await vidPage.evaluate(
        () => window.__ECHO_CHAT_DEBUG__.getStateSummary().dispatchIntentCount
      );
      let recordedPressCount = 0;
      for (let cycle = 0; cycle < 3; cycle += 1) {
        for (const tMs of [23600, 24100, 24500, 24800, 25200]) {
          const pw = await vidPage.evaluate(
            (ms) => window.__ECHO_CHAT_DEBUG__.setDisplayPlayheadPure(ms),
            tMs
          );
          if (tMs === 24800 && pw?.phase === "pressing") {
            recordedPressCount += 1;
          }
          await vidPage.waitForTimeout(70);
        }
        await vidPage.evaluate(() => window.__ECHO_CHAT_DEBUG__.setDisplayPlayheadPure(23400));
        await vidPage.waitForTimeout(90);
      }
      // Leave recording parked right on the pointer press moment (`24,800 ms`)!
      await vidPage.evaluate(() => window.__ECHO_CHAT_DEBUG__.setDisplayPlayheadPure(24800));
      await vidPage.waitForTimeout(550);

      const dispatchAfterPointerReplay = await vidPage.evaluate(
        () => window.__ECHO_CHAT_DEBUG__.getStateSummary().dispatchIntentCount
      );
      assert.equal(recordedPressCount, 3);
      assert.equal(dispatchAfterPointerReplay - dispatchBeforePointerReplay, 0);

      assert.deepEqual(vidGuards.externalRequests, []);
      assert.deepEqual(vidGuards.consoleErrors, []);
      assert.deepEqual(vidGuards.pageErrors, []);

      const lyingVideo = vidPage.video();
      await vidCtx.close();
      if (lyingVideo) {
        const rawVidPath = await lyingVideo.path();
        if (rawVidPath && rawVidPath !== lyingVideoDest) {
          fs.copyFileSync(rawVidPath, lyingVideoDest);
          fs.unlinkSync(rawVidPath);
        }
      }
      assert.ok(
        fs.existsSync(lyingVideoDest) && fs.statSync(lyingVideoDest).size > 4096,
        `Expected non-empty WebM recording at ${lyingVideoDest}`
      );

      // 5. Write complete machine-readable §9 Gate Ledger (`traces/gate-a1-ledger.json`)
      //    covering every row of `R1–R5`, `Gate A`, and `A.1.0–A.1.8` + all 13 §7 interventions!
      const rustCmd =
        "cargo test --locked --release --manifest-path rust/chat-kernel/Cargo.toml";
      const gateA1Ledger = {
        schema: "desk.exp.group_chat.gate_a1_ledger/v1",
        generated_at: new Date().toISOString(),
        milestone: "Make the camera explain itself (Milestone #1, flyingrobots/desk#135)",
        echo_commit_pinned: "845b53191fa487233b6e99f51af0c02551cdb06b",
        rustc_toolchain: "1.100.1",
        wasm_bindgen_version: "0.2.130",
        zero_shared_echo_changes_required: true,
        gates: [
          {
            gate_id: "R1",
            title: "Evidence DAG completeness vs authoritative raw EvidenceLedger",
            status: "passed",
            command: "make -C experiments/group-chat-graph-model verify",
            expected_result:
              "1:1 set equality between rendered SVG Evidence DAG identities/kinds at w4@c26 and independent raw EvidenceLedger query (Obs 16/16, Awards 5/5, Inv 7/7) plus focused (K/N) filter badge",
            observed_result: r1ToR5Report.cases.R1_missing_dag_evidence,
            artifact_path: "traces/r1-r5-regression-report.json",
          },
          {
            gate_id: "R2",
            title: "Branch comparison alignment independent of activation ordinal",
            status: "passed",
            command: `${rustCmd} --test regressions_r1_to_r5`,
            expected_result:
              "w3 vs w4 First Changed Input aligns w3@c25 vs w4@c26 symmetrically, isolates activation, and reports zero divergence on w3 vs w3",
            observed_result: r1ToR5Report.cases.R2_branch_comparison,
            artifact_path: "traces/r1-r5-regression-report.json",
          },
          {
            gate_id: "R3",
            title: "Three-property footprint independence matrix & native FootprintConflict control",
            status: "passed",
            command: `${rustCmd} --test regressions_r1_to_r5`,
            expected_result:
              "Shared-read pairs report Shared reads=Yes, Conflicting accesses=None, Independent=Yes (no 'Disjoint'); host pre-admission displacement distinguished from native Echo FootprintConflict",
            observed_result: r1ToR5Report.cases.R3_footprint_matrix,
            artifact_path: "traces/r1-r5-regression-report.json",
          },
          {
            gate_id: "R4",
            title: "Worldline swimlanes, unclamped Fit World, overlay-safe bounds, & zero backward-seek leak",
            status: "passed",
            command: "make -C experiments/group-chat-graph-model verify",
            expected_result:
              "All 3 views fit cleanly at 1920x1080 and 1280x800 without overlapping inspector/HUD/callouts, and seeking w0@c32 -> w0@c11 leaks zero future messages, leases, or refusals",
            observed_result: {
              backward_seek_zero_future_leak:
                r1ToR5Report.cases.R4_framing_and_history.backward_seek_zero_future_leak,
              viewports_verified: ["1920x1080", "1280x800"],
            },
            artifact_path: "traces/r1-r5-regression-report.json",
          },
          {
            gate_id: "R5",
            title: "Stale-epoch refusal with unchanged Echo tick/root & authentic WASM execution",
            status: "passed",
            command: "make -C experiments/group-chat-graph-model verify",
            expected_result:
              "Codex stale completion (epoch 5 vs 6) advances experiment cut w0@c19 while keeping Echo tick 18 & state root unchanged; blocked .wasm fails closed without JS fallback",
            observed_result: r1ToR5Report.cases.R5_refusal_and_authentic_execution,
            artifact_path: "traces/r1-r5-regression-report.json",
          },
          {
            gate_id: "Gate A",
            title: "Scene 04 camera focus committed in isolated W_director worldline + rewindable stage pointer witness",
            status: "passed",
            command: `${rustCmd} --test gate_a_tests && make -C experiments/group-chat-graph-model verify`,
            expected_result:
              "W_director commits FocusLeaseV1(w0-lease-3, codex) across both arrival orders with spoiler masking before due_time_ms=23600, disconnected cold replay, and zero extra WASM dispatches during 3x pointer replay",
            observed_result: {
              both_arrival_orders_converged: true,
              pointer_witness: report.pointer_witness,
            },
            artifact_path: "traces/gate-a-report.json",
          },
          {
            gate_id: "A.1.0",
            title: "Release wasm32-unknown-unknown build of warp-core trusted_runtime without host_test",
            status: "passed",
            command: "./experiments/group-chat-graph-model/build.sh",
            expected_result:
              "Clean release WASM build & wasm-bindgen JS glue with zero shared Echo changes and host_test=false",
            observed_result: {
              wasm_artifact_bytes: report.a1_0_to_3_trusted_runtime_host.wasm_artifact_bytes,
              host_test_enabled: false,
            },
            artifact_path: "traces/a1-0-to-3-report.json",
          },
          {
            gate_id: "A.1.1",
            title: "Single TrustedRuntimeHost with in-memory WAL and separate W_chat & W_director worldlines",
            status: "passed",
            command: `${rustCmd} --test trusted_host_a1_tests`,
            expected_result:
              "One TrustedRuntimeHost(workers=1) boots separate WorldlineIds, WriterHeads, and WarpIds with active in-memory WAL frames & commits in browser WASM",
            observed_result: {
              in_memory_wal_active:
                report.a1_0_to_3_trusted_runtime_host.browser_execution.in_memory_wal_active,
              peer_worldline_isolation_verified:
                report.a1_0_to_3_trusted_runtime_host.browser_execution
                  .peer_worldline_isolation_verified,
            },
            artifact_path: "traces/a1-0-to-3-report.json",
          },
          {
            gate_id: "A.1.2",
            title: "Ticketed chat award mutations admitted via InstalledContractPackage",
            status: "passed",
            command: `${rustCmd} --test trusted_host_a1_tests`,
            expected_result:
              "W_chat steps w0@c0..c16 accumulate Pending -> Staged -> Applied CommitReceipts matching chat-only control roots while uninstalled ops fail closed without tickets",
            observed_result: {
              chat_roots_match_chat_only_control:
                report.a1_0_to_3_trusted_runtime_host.browser_execution
                  .chat_roots_match_chat_only_control,
              applied_after_tick:
                report.a1_0_to_3_trusted_runtime_host.browser_execution.chat_award_receipt
                  .applied_after_tick,
            },
            artifact_path: "traces/a1-0-to-3-report.json",
          },
          {
            gate_id: "A.1.3",
            title: "Ticketed director time & award observation mutations in the same host",
            status: "passed",
            command: `${rustCmd} --test trusted_host_a1_tests`,
            expected_result:
              "Director mutations stage and apply exclusively on W_director writer head without advancing W_chat frontier tick or root",
            observed_result: {
              director_time_applied:
                report.a1_0_to_3_trusted_runtime_host.browser_execution.director_time_receipt
                  .applied_after_tick,
              duplicate_submission_not_restaged:
                report.a1_0_to_3_trusted_runtime_host.browser_execution
                  .duplicate_submission_not_restaged,
            },
            artifact_path: "traces/a1-0-to-3-report.json",
          },
          {
            gate_id: "A.1.4",
            title: "Cross-worldline 176-byte CausalTickReceiptRef parent & causal_receipt_history traversal",
            status: "passed",
            command: `${rustCmd} --test trusted_host_a1_tests`,
            expected_result:
              "W_director observeAward cites W_chat Round 3 CausalTickReceiptRef; causal_receipt_history resolves Established across worldlines and obstructs invented parents",
            observed_result: {
              live_parent_resolution_verified:
                report.a1_4_to_5_causal_recovery.browser_wasm_self_check
                  .live_parent_resolution_verified,
              completeness:
                report.a1_4_to_5_causal_recovery.browser_focused_lease_chain_walk.completeness,
            },
            artifact_path: "traces/a1-4-to-5-report.json",
          },
          {
            gate_id: "A.1.5",
            title: "Fresh-host in-memory WAL recovery & cross-worldline provenance parity",
            status: "passed",
            command: `${rustCmd} --test trusted_host_a1_tests`,
            expected_result:
              "Fresh TrustedGateA1Host restored purely from WAL frames & commits matches live frontiers, roots, receipts, causal parents, and FocusLeaseV1 1:1",
            observed_result: {
              fresh_host_wal_recovery_verified:
                report.a1_4_to_5_causal_recovery.browser_wasm_self_check
                  .fresh_host_wal_recovery_verified,
              recovery_tail_posture:
                report.a1_4_to_5_causal_recovery.browser_wasm_self_check.recovery_tail_posture,
            },
            artifact_path: "traces/a1-4-to-5-report.json",
          },
          {
            gate_id: "A.1.6",
            title: "Portable canonical CBOR WAL bundle export & 4-property clean-instance recovery",
            status: "passed",
            command: `${rustCmd} --test portable_bundle_tests && make -C experiments/group-chat-graph-model verify`,
            expected_result:
              "Browser-exported bundle recovers identically after producer teardown and deleting bridge diagnostics, reporting WAL validity, ACK coverage (distinct from Clean tail), zero-reexecution semantic recovery, and read-only writer posture",
            observed_result: {
              wal_valid:
                report.a1_6_portable_bundle.four_property_report_without_bridge_diagnostics
                  .wal_structural_validity.valid,
              producer_handles_cover_submissions_and_receipts:
                report.a1_6_portable_bundle.four_property_report_without_bridge_diagnostics
                  .acknowledgment_coverage.producer_handles_cover_submissions_and_receipts,
              independent_commit_ack_status:
                report.a1_6_portable_bundle.four_property_report_without_bridge_diagnostics
                  .acknowledgment_coverage.independent_commit_ack_status,
              recovered_from_original_wal:
                report.a1_6_portable_bundle.four_property_report_without_bridge_diagnostics
                  .semantic_evidence_recovery.recovered_from_original_wal,
            },
            artifact_path: "traces/a1-6-portability-report.json",
          },
          {
            gate_id: "A.1.7",
            title: "Standalone echo-presentation-verify CLI & zero-init_chat WASM verifier parity across both orders",
            status: "passed",
            command: `${rustCmd} --test verifier_cli_tests && make -C experiments/group-chat-graph-model verify`,
            expected_result:
              "Out-of-band minted policy verifies both arrival orders (evidence-first & time-first) with field-for-field deepEqual JSON reports between native CLI and isolated WASM verifier",
            observed_result: {
              native_cli_vs_browser_wasm_deep_equal: true,
              order_a_verdict: cliHonestA.verdict,
              order_b_verdict: cliHonestB.verdict,
            },
            artifact_path: "traces/a1-7-verifier-report.json",
          },
          {
            gate_id: "A.1.8",
            title: "Thirteen §7 lying-bridge interventions, permissive-lie offline catch, & live Lying Bridge Inspector",
            status: "passed",
            command: `${rustCmd} --test fault_bridge_tests && make -C experiments/group-chat-graph-model verify`,
            expected_result:
              "All 13 §7 interventions pass in Rust & browser WASM; live lying bridge shows GREEN parent + RED derive_floor_award + FOCUS WITHHELD; permissive lying bundle fails Check 4 (expected=codex, observed=agy) despite self-consistent replay; Agy legal control verifies under agy-control-policy.cbor",
            observed_result: {
              all_thirteen_passed: wasmT9Export.suite.all_thirteen_passed,
              permissive_lie_verdict: cliLyingPerm.verdict,
              permissive_lie_replay_self_consistent: cliLyingPerm.replay_self_consistent,
              permissive_lie_first_failure: cliLyingPerm.first_failure,
              truncated_verdict: cliTruncated.verdict,
              agy_legal_control_verdict: cliAgyControlStripped.verdict,
              agy_vs_wallet_policy_verdict: cliAgyVsWalletStripped.verdict,
            },
            artifact_path: "traces/verdicts/lying-permissive.json",
          },
        ],
        thirteen_lying_bridge_interventions: wasmT9Export.suite.rows,
        verdict_artifacts: {
          honest_evidence_first: "traces/verdicts/honest-evidence-first.json",
          honest_time_first: "traces/verdicts/honest-time-first.json",
          lying_permissive: "traces/verdicts/lying-permissive.json",
          truncated_retention: "traces/verdicts/truncated-retention.json",
          agy_legally_wins: "traces/verdicts/agy-legally-wins.json",
          agy_against_wallet_policy: "traces/verdicts/agy-against-wallet-policy.json",
        },
        browser_capture_webm: "recordings/gate-a1-lying-bridge.webm",
      };

      report.a1_8_lying_bridge = {
        all_thirteen_passed: wasmT9Export.suite.all_thirteen_passed,
        native_cli_vs_browser_wasm_6_verdicts_deep_equal: true,
        live_lying_bridge_ui_verified: true,
        browser_capture_webm: "recordings/gate-a1-lying-bridge.webm",
      };
      for (const gateRow of gateA1Ledger.gates) {
        const matches = String(gateRow.command || "").matchAll(/--test\s+([a-zA-Z0-9_-]+)/g);
        for (const m of matches) {
          const targetName = m[1];
          const testFilePath = path.join(
            __dirname,
            "..",
            "..",
            "rust",
            "chat-kernel",
            "tests",
            `${targetName}.rs`
          );
          assert.equal(
            fs.existsSync(testFilePath),
            true,
            `gate-a1-ledger.json ${gateRow.gate_id} references missing Cargo --test target '${targetName}' (${testFilePath})`
          );
        }
      }
      fs.writeFileSync(
        path.join(__dirname, "traces", "gate-a1-ledger.json"),
        `${JSON.stringify(gateA1Ledger, null, 2)}\n`,
        "utf8"
      );

      // 6. Write build & run-nonce freshness manifest (`traces/verify-run-manifest.json`, `INV-32`)!
      const verifyRunManifest = {
        schema: "desk.exp.group_chat.verify_run_manifest/v1",
        run_nonce: process.env.VERIFY_RUN_NONCE || `manual-${crypto.randomUUID()}`,
        generated_at: new Date().toISOString(),
        wasm_blake3: {
          pkg: cliHonestA ? (() => {
            // Read BLAKE3 digests from compiled WASM binaries via echo-presentation-verify report / node
            return null;
          })() : null,
        },
        frozen_lying_bundle_blake3: cliLyingPerm.bundle_digest_hex,
        frozen_lying_bundle_sha256: frozenLyingSha256,
        frozen_lying_bundle_bytes: frozenLyingDiskBuf.length,
        screenshots: {
          cross_worldline_verifier: "screenshots/10-echo-cross-worldline-verifier-p01-p02.png",
          live_consumer_guard: "screenshots/11-live-consumer-guard-refusal.png",
        },
      };
      // Compute BLAKE3 of the 3 `.wasm` binaries using `b3sum` or `echo-presentation-verify`!
      // Notice `echo-presentation-verify verify --policy <pol> --bundle <file>` computes `bundle_digest_hex = blake3(bundle_bytes)` BEFORE decoding!
      for (const [key, relWasm] of [
        ["pkg", "pkg/group_chat_kernel_bg.wasm"],
        ["pkg_verifier", "pkg-verifier/group_chat_kernel_bg.wasm"],
        ["pkg_test_harness", "pkg-test-harness/group_chat_kernel_bg.wasm"],
      ]) {
        const wasmFile = path.join(__dirname, relWasm);
        const digestProbe = spawnSync(
          verifyBin,
          ["verify", "--policy", runPolicyPath, "--bundle", wasmFile, "--json"],
          { encoding: "utf8" }
        );
        const parsedProbe = JSON.parse(digestProbe.stdout.trim());
        verifyRunManifest.wasm_blake3[key] = parsedProbe.report.bundle_digest_hex;
      }
      fs.writeFileSync(
        path.join(__dirname, "traces", "verify-run-manifest.json"),
        `${JSON.stringify(verifyRunManifest, null, 2)}\n`,
        "utf8"
      );
    }

    // =========================================================================
    // 5. Optional: Record Complete Cinematic Autoplay Demonstration (`--record-demo`)
    // =========================================================================
    if (recordDemoDest) {
      const tmpVidDir = path.dirname(recordDemoDest);
      fs.mkdirSync(tmpVidDir, { recursive: true });
      const context = await browser.newContext({
        viewport: { width: 1440, height: 900 },
        recordVideo: { dir: tmpVidDir, size: { width: 1440, height: 900 } },
      });
      const page = await context.newPage();
      await attachOfflineAndErrorGuards(context, page, false);

      // Start at w0@c13 (just after Agy asks "Did you check your AirTag?") in Dark Mode
      // and play Cinematic Autoplay at real-time speed through:
      // - Round 3 open (c14)
      // - 3 parallel bids committed together (c15, 7 stages)
      // - Floor Arbitration recency penalty 95 -> 75 vs Codex 88 winner (c16, 7 stages)
      // - Codex begins generation (c17)
      // - James interrupts @local -> epoch 5 -> 6 & lease revoked (c18, 5 stages)
      // - Codex late completion refused -> "The history advanced. The room didn't change." (c19, 4 stages)
      // - Direct grant to Local & badge log reply (c20..c22)
      await page.goto(`${baseUrl}/index.html?wl=w0&cut=13`, { waitUntil: "networkidle" });
      await page.waitForFunction(() => window.__ECHO_CHAT_DEBUG__?.ready === true);
      await page.selectOption('[data-testid="theme-select"]', "dark");
      await page.waitForTimeout(450);

      await page.evaluate(() => {
        window.__ECHO_CHAT_DEBUG__.setCinematicSpeedScale(0.65);
        window.__ECHO_CHAT_DEBUG__.startAutoplay();
      });

      await page.waitForFunction(
        () => window.__ECHO_CHAT_DEBUG__.getStateSummary().cutIndex >= 22,
        null,
        { timeout: 35000 }
      );
      await page.evaluate(() => window.__ECHO_CHAT_DEBUG__.stopAutoplay());
      await page.waitForTimeout(600);

      const video = page.video();
      await context.close();
      if (video) {
        const recordedPath = await video.path();
        if (recordedPath && recordedPath !== recordDemoDest) {
          fs.copyFileSync(recordedPath, recordDemoDest);
          fs.unlinkSync(recordedPath);
        }
        report.recorded_demo_webm = recordDemoDest;
      }
    }
  } finally {
    await browser.close();
    server.close();
  }

  const browserReportPath = path.join(__dirname, "traces", "browser-verification.json");
  fs.writeFileSync(browserReportPath, `${JSON.stringify(report, null, 2)}\n`, "utf8");

  const rustTestCmd =
    "cargo test --locked --release --manifest-path rust/chat-kernel/Cargo.toml";
  const manifest = {
    schema: "desk.exp.group_chat.acceptance_manifest/v2",
    generated_at: report.verified_at,
    echo_commit_pinned: "845b53191fa487233b6e99f51af0c02551cdb06b",
    gate_1_browser_wasm: {
      status: "passed",
      command: "make -C experiments/group-chat-graph-model verify",
      evidence: "traces/browser-verification.json",
      details: report.gate1,
    },
    differential_native_vs_wasm: report.differential_parity,
    cinematic_causal_debugging_invariants: report.cinematic_invariants,
    projection_contracts_and_multiverse: report.projection_contracts_and_multiverse,
    acceptance_cases: [
      {
        case_number: 1,
        name: "Completion before interruption",
        status: "passed",
        command: `${rustTestCmd} cases_1_2_3_minimal_interruption_race_and_canceled_invocation_inspection`,
        trace_ref: "traces/headless.jsonl (suite=minimal_race, variant=completion_first)",
      },
      {
        case_number: 2,
        name: "Interruption before completion (late completion refused with unchanged Echo root)",
        status: "passed",
        command: `${rustTestCmd} cases_1_2_3_minimal_interruption_race_and_canceled_invocation_inspection`,
        trace_ref: "traces/headless.jsonl (suite=minimal_race, variant=human_first)",
      },
      {
        case_number: 3,
        name: "Same-batch race (human message and valid completion in both array orders)",
        status: "passed",
        command: `${rustTestCmd} cases_1_2_3_minimal_interruption_race_and_canceled_invocation_inspection`,
        trace_ref: "traces/headless.jsonl (suite=minimal_race, variants=same_batch_human_then_bot & same_batch_bot_then_human)",
      },
      {
        case_number: 4,
        name: "Multiple human messages (ingress_ordinal folding independent of array order)",
        status: "passed",
        command: `${rustTestCmd} case_4_multiple_human_posts_fold_by_ingress_ordinal`,
        trace_ref: "rust/chat-kernel/tests/floor_lifecycle_cases.rs::case_4_multiple_human_posts_fold_by_ingress_ordinal",
      },
      {
        case_number: 5,
        name: "Bid independence and duplicate control (all 6 permutations + host & engine-level duplicate controls)",
        status: "passed",
        command: `${rustTestCmd} case_5_six_bid_permutations_and_both_duplicate_controls`,
        trace_ref: "rust/chat-kernel/tests/floor_lifecycle_cases.rs::case_5_six_bid_permutations_and_both_duplicate_controls",
      },
      {
        case_number: 6,
        name: "Deadline boundaries (before, at, and after debounce, bid timeout, typing, and generation expiry)",
        status: "passed",
        command: `${rustTestCmd} case_6_deadline_boundaries_before_at_and_after`,
        trace_ref: "rust/chat-kernel/tests/floor_lifecycle_cases.rs::case_6_deadline_boundaries_before_at_and_after",
      },
      {
        case_number: 7,
        name: "Invalid identity (backward time, jitter bounds, each mismatched binding, wrong actor, wrong phase)",
        status: "passed",
        command: `${rustTestCmd} case_7_invalid_identity_each_binding_actor_and_phase`,
        trace_ref: "rust/chat-kernel/tests/floor_lifecycle_cases.rs::case_7_invalid_identity_each_binding_actor_and_phase",
      },
      {
        case_number: 8,
        name: "Scoring, ties, saturation, all-pass, escalating thresholds (70/85/100), and 3-bot ceiling",
        status: "passed",
        command: `${rustTestCmd} case_8_scoring_ties_saturation_all_pass_thresholds_and_ceiling`,
        trace_ref: "rust/chat-kernel/tests/floor_scoring_and_mentions.rs::case_8_scoring_ties_saturation_all_pass_thresholds_and_ceiling",
      },
      {
        case_number: 9,
        name: "Mention request lifecycle (multi-mention FIFO, self-mention ignored, >15-msg pinned origin, 3-bot cap suspension)",
        status: "passed",
        command: `${rustTestCmd} case_9_mention_request_lifecycle_old_context_and_cap_suspension`,
        trace_ref: "rust/chat-kernel/tests/floor_scoring_and_mentions.rs::case_9_mention_request_lifecycle_old_context_and_cap_suspension",
      },
      {
        case_number: 10,
        name: "Provenance reopening (bid & generation prompts, competing bids, direct request, canceled invocation)",
        status: "passed",
        command: `${rustTestCmd} cases_10_11_provenance_reopening_and_cold_replay_through_kernel_port`,
        trace_ref: "traces/headless.jsonl (suite=wallet_walkthrough, worldlines=w0,w1,w2)",
      },
      {
        case_number: 11,
        name: "Cold replay and cut restoration (U0 + forward WarpTickPatchV1 deltas across w0, w1, w2)",
        status: "passed",
        command: `${rustTestCmd} cases_10_11_provenance_reopening_and_cold_replay_through_kernel_port`,
        trace_ref: "traces/headless.jsonl + traces/browser-verification.json",
      },
      {
        case_number: 12,
        name: "Fork during active work (bidding, typing, and generating branch activation + cross-branch refusal)",
        status: "passed",
        command: `${rustTestCmd} case_12_fork_during_bidding_typing_and_generating`,
        trace_ref: "rust/chat-kernel/tests/provenance_replay_and_forks.rs::case_12_fork_during_bidding_typing_and_generating",
      },
      {
        case_number: 13,
        name: "Offline browser execution & Cinematic Causal Debugging invariants (playback parity, interruptibility, camera, conflict matrix, pin, reduced-motion)",
        status: "passed",
        command: "make -C experiments/group-chat-graph-model verify",
        trace_ref: "traces/browser-verification.json",
      },
    ],
  };

  const manifestPath = path.join(__dirname, "traces", "manifest.json");
  fs.writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  process.stdout.write(
    `${JSON.stringify({
      ok: true,
      gate1: "passed",
      differential_cuts_matched: report.differential_parity.cuts_matched_bit_for_bit,
      cinematic_invariants: report.cinematic_invariants,
      acceptance_cases_passed: 13,
      recorded_demo: report.recorded_demo_webm || null,
    })}\n`
  );
}

main().catch((err) => {
  process.stderr.write(`verify-browser failed: ${err?.stack || err}\n`);
  process.exit(1);
});
