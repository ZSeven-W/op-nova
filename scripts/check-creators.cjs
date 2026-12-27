// Standalone browser checks. The YouTube SDK is a local fixture. The Quest PWA
// is served on a loopback subpath, installed and reopened while offline.
"use strict";
const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const { chromium } = require("playwright-core");
const binary = path.resolve(process.argv[2] || "target/release/op-nova");
const chrome =
  process.env.CHROME_BIN ||
  (process.platform === "darwin"
    ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
    : "/usr/bin/google-chrome");

function call(home, project, method, args) {
  return JSON.parse(
    execFileSync(binary, ["--project", project, method, JSON.stringify(args)], {
      env: { ...process.env, OP_NOVA_HOME: home, OP_NOVA_LANG: "zh-CN" },
      timeout: 40000,
    })
  );
}
const mock = [
  "window.events=[]; window.callbacks={};",
  "window.ytgame={game:{",
  " firstFrameReady(){events.push('frame:'+draws)},gameReady(){events.push('ready:'+draws)}},",
  "system:{isAudioEnabled(){events.push('audio');return false},",
  "onAudioEnabledChange(fn){callbacks.audio=fn},",
  "onPause(fn){callbacks.pause=fn},onResume(fn){callbacks.resume=fn}}};",
].join("");
async function youtube(browser, kit) {
  const page = await browser.newPage({ viewport: { width: 720, height: 405 } });
  const errors = [],
    urls = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  await page.route(/^https?:/, (r) => {
    urls.push(r.request().url());
    if (r.request().url() === "https://www.youtube.com/game_api/v1")
      return r.fulfill({ body: mock, contentType: "text/javascript" });
    return r.abort();
  });
  await page.addInitScript(() => {
    window.requestAnimationFrame = (fn) => (window.tick = fn);

    window.draws = 0;
    const fill = CanvasRenderingContext2D.prototype.fillText;
    CanvasRenderingContext2D.prototype.fillText = function (...args) {
      window.draws++;
      return fill.apply(this, args);
    };
  });
  await page.goto(pathToFileURL(path.join(kit.folder, "index.html")).href);
  await page.waitForFunction(() => typeof window.tick === "function", null, {
    polling: 50,
    timeout: 10000,
  });
  const result = await page.evaluate(() => {
    const next = () => {
      window.tick(++window.tickNo * 16);
      return window.draws;
    };
    window.tickNo = 0;
    const initial = window.draws;
    const first = next();
    callbacks.pause();
    const stopped = next();
    document.dispatchEvent(new Event("visibilitychange"));
    const hidden = next();
    callbacks.resume();
    const resumed = next();
    const media = document.createElement("video");
    document.body.appendChild(media);
    callbacks.audio(false);
    const muted = media.muted;
    callbacks.audio(true);
    return { initial, first, stopped, hidden, resumed, events, muted, restored: !media.muted };
  });
  assert.equal(result.initial, 0);
  assert(result.first > 0 && result.first === result.stopped && result.hidden === result.stopped);
  assert(result.resumed > result.stopped && result.muted && result.restored);
  assert.deepEqual(result.events, ["audio", "frame:" + result.first, "ready:" + result.first]);
  assert.deepEqual(urls, ["https://www.youtube.com/game_api/v1"]);
  assert.deepEqual(errors, []);
  await page.close();
  console.log("YouTube SDK order, painted canvas, pause, visibility, resume and sound preferences passed.");
}
async function horizon(browser, kit) {
  const mime = {
    js: "text/javascript",
    webmanifest: "application/manifest+json",
    html: "text/html",
    png: "image/png",
    jpg: "image/jpeg",
    css: "text/css",
  };
  const known = new Set(fs.readdirSync(kit.folder));
  let hits = 0;
  const server = http.createServer((req, res) => {
    const file = req.url.slice("/quest/".length);
    if (!req.url.startsWith("/quest/") || !known.has(file)) {
      res.writeHead(404);
      res.end();
      return;
    }
    hits++;
    res.writeHead(200, { "Content-Type": mime[file.split(".").pop()] });
    res.end(fs.readFileSync(path.join(kit.folder, file)));
  });
  const context = await browser.newContext();
  try {
    await new Promise((ok, fail) => server.once("error", fail).listen(0, "127.0.0.1", ok));
    const url = "http://127.0.0.1:" + server.address().port + "/quest/";
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(url + "index.html");
    await page.waitForFunction(
      () => navigator.serviceWorker.controller && document.getElementById("status").hidden,
      null,
      { timeout: 15000 }
    );
    const cache = await page.evaluate(async () => ({
      scope: (await navigator.serviceWorker.ready).scope,
      keys: (await (await caches.open((await caches.keys())[0])).keys()).map(
        (x) => new URL(x.url).pathname
      ),
    }));
    assert.equal(cache.scope, url);
    assert(cache.keys.every((p) => p.startsWith("/quest/")));
    assert(cache.keys.includes("/quest/game.js") && cache.keys.includes("/quest/index.html"));
    const count = hits;
    await context.setOffline(true);
    const result = await page.goto(url);
    assert(result.fromServiceWorker());
    await page.waitForFunction(() => document.getElementById("status").hidden, null, { timeout: 10000 });
    assert.equal(await page.title(), kit.name);
    assert.equal(count, hits);
    assert.deepEqual(errors, []);
    console.log("Quest manifest, subpath cache scope, offline replay and local assets passed.");
  } finally {
    await context.close();
    server.close();
  }
}
(async () => {
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), "nova-creators-"));
  const browser = await chromium.launch({
    executablePath: chrome,
    headless: true,
    args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--disable-background-networking"],
  });
  try {
    const home = path.join(temp, "settings");
    const { project } = call(home, path.join(temp, "root"), "game", {
      op: "starter",
      idea: 2,
      dimension: "3D",
    });
    call(home, project, "game", { op: "tune", values: { goal: 4, speed: 9, lives: 8 } });
    const make = (target) => call(home, project, "publish", { op: "prepare", target });
    for (const target of ["unity-spark", "playground", "roblox"]) {
      const kit = make(target);
      assert(kit.prompt.includes("= 9") && kit.prompt.includes("= 4"));
      assert.equal(path.resolve(kit.kit, kit.handoff.entry), path.join(kit.folder, "index.html"));
      assert.equal(kit.handoff.asset_dir, "Assets");
      for (const file of kit.handoff.assets)
        assert(fs.statSync(path.join(kit.kit, kit.handoff.asset_dir, file)).size > 0);
      const models = kit.handoff.assets.filter((e) => e.endsWith(".glb"));
      if (target === "playground") {
        assert(!models.length && kit.handoff.assets.every((e) => /\.(png|jpg)$/.test(e)));
      } else {
        assert(models.length >= 3);
        for (const file of models) {
          assert.equal(
            fs
              .readFileSync(path.join(kit.kit, "Assets", file))
              .subarray(0, 4)
              .toString(),
            "glTF"
          );
        }
      }
      console.log(target, kit.handoff.assets.length, "assets, role formats and tuned prompt passed.");
    }
    await youtube(browser, make("youtube"));
    await horizon(browser, make("meta-horizon"));
  } finally {
    await browser.close();
    fs.rmSync(temp, { force: true, recursive: true });
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
