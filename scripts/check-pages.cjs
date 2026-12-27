// Exercise the generated site at a subpath, using only a loopback server.
// This catches accidental absolute paths and failures in sandboxed frames.
"use strict";
const assert = require("node:assert/strict");
const { chromium } = require("playwright-core");
const path = require("node:path");
const fs = require("node:fs");
const http = require("node:http");
const root = path.resolve(__dirname, "..", "out", "pages");
const mime = {
  html: "text/html; charset=utf-8",
  css: "text/css",
  js: "text/javascript",
  jpg: "image/jpeg",
  webp: "image/webp",
  png: "image/png",
  zip: "application/zip",
};
const server = http.createServer((req, res) => {
  const file = req.url.split("?")[0];
  const fail = () => {
    res.writeHead(404);
    res.end();
  };
  if (!file.startsWith("/op-nova/")) return fail();
  const target = path.resolve(root, file.slice(9) + (file.endsWith("/") ? "index.html" : ""));
  if (!target.startsWith(root + path.sep) || !fs.existsSync(target) || !fs.statSync(target).isFile())
    return fail();
  res.writeHead(200, {
    "Content-Type": mime[path.extname(target).slice(1)],
    "X-Content-Type-Options": "nosniff",
  });
  res.end(fs.readFileSync(target));
});
(async () => {
  const b = await chromium.launch({
    executablePath:
      process.env.CHROME_BIN ||
      (process.platform === "darwin"
        ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
        : "/usr/bin/google-chrome"),
    headless: true,
    args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--disable-background-networking"],
  });
  try {
    await new Promise((ok, fail) => server.once("error", fail).listen(0, "127.0.0.1", ok));
    const base = "http://127.0.0.1:" + server.address().port + "/op-nova/";
    const p = await b.newPage({ viewport: { width: 1340, height: 914 }, hasTouch: true });
    p.setDefaultTimeout(12000);
    const errors = [];
    p.on("pageerror", (err) => errors.push(err.message.slice(0, 130)));
    p.on("console", (m) => {
      if (m.type() === "error") errors.push(m.text().slice(0, 160));
    });
    p.on("response", (r) => {
      if (!r.ok()) errors.push(r.url().slice(0, 155));
    });
    await p.route(/^https?:/, (r) =>
      r.request().url().startsWith(base) ? r.continue() : (errors.push("External request"), r.abort())
    );
    await p.addInitScript(() => {
      const original = CanvasRenderingContext2D.prototype.fillText;
      window.novaDraws = 0;
      CanvasRenderingContext2D.prototype.fillText = function (val, ...args) {
        if (args[0] === 102 && args[1] === 86) window.koiScore = Number(val);
        window.novaDraws++;
        return original.call(this, val, ...args);
      };
    });
    async function snap(name) {
      if (process.env.OP_NOVA_QA) {
        fs.mkdirSync(process.env.OP_NOVA_QA, { recursive: true });
        await p.screenshot({ path: path.join(process.env.OP_NOVA_QA, name + ".png") });
      }
    }
    await p.goto(base);
    if (errors.length) throw Error(errors.join(" "));
    assert.equal(await p.locator("#rows tr").count(), 8);
    await p.locator("#shot").evaluate((el) => el.decode());
    await snap("gallery");
    for (const width of [1024, 768, 390, 320]) {
      await p.setViewportSize({ width, height: 850 });
      assert.equal(
        await p.evaluate(() => document.documentElement.scrollWidth > innerWidth),
        false,
        "overflow " + width
      );
      if (width === 390) await snap("phone");
    }
    await p.setViewportSize({ width: 1240, height: 845 });
    for (let i = 0; i < 4; i++)
      for (let j = 0; j < 2; j++) {
        await p.locator("#games button").nth(i).click();
        await p.locator("#dimensions button").nth(j).click();
        await p.selectOption("#round", String(i));
        const dest = await p.locator("#open").getAttribute("href");
        await p.locator("#shot").evaluate((el) => el.decode());
        assert.equal(await p.locator("#chart polyline").evaluate((el) => el.points.length), 270);
        await p.click("#play");
        const play = p.frameLocator("#game");
        await play.locator("#play").waitFor({ state: "visible" });
        if (errors.length) throw Error(errors.join(" "));
        await play.locator("#status").waitFor({ state: "hidden" });
        const f = p.frames().find((frame) => frame.url() === base + dest);
        assert(f, dest);
        await f.waitForFunction(() => window.novaDraws > 1);
        await play.locator("#play").click();
        if (i === 0 && j === 1) {
          await p.click("#again");
          await play.locator("#play").waitFor({ state: "visible" });
          await play.locator("#status").waitFor({ state: "hidden" });
          await snap("underwater");
        }
        await p.click("#play");
        assert(await p.isVisible("#shot"));
      }
    await p.locator(".links .koi").click();
    await p.waitForURL(base + "koi/");
    await p.waitForFunction(() => window.koiScore === 0);
    await p.mouse.move(654, 431);
    await p.keyboard.press("Space");
    await p.waitForFunction(() => window.koiScore > 0);
    await snap("lotus");
    await p.click("#toggle");
    assert.equal(await p.locator("#toggle").getAttribute("aria-pressed"), "true");
    await p.click("#resume");
    assert.equal(await p.locator("#toggle").getAttribute("aria-pressed"), "false");
    await p.setViewportSize({ width: 390, height: 844 });
    await p.click("#restart");
    await p.waitForFunction(() => window.koiScore === 0);
    await snap("lotus-phone");
    const pad = await p.locator("#stick").boundingBox();
    assert(pad && pad.y + pad.height < 844);
    await p.mouse.move(pad.x + pad.width / 2, pad.y + pad.height / 2);
    await p.mouse.down();
    await p.mouse.move(pad.x + pad.width * 0.92, pad.y + pad.height * 0.48);
    await p.locator("#dash").tap();
    await p.waitForFunction(() => window.koiScore > 0);
    await p.mouse.up();
    await p.click("#restart");
    await p.waitForFunction(() => window.koiScore === 0);
    await p.touchscreen.tap(203, 446);
    await p.waitForFunction(() => window.koiScore > 0);
    await p.locator("nav a").click();
    await p.waitForURL(base);
    await p.getByText("同画面历史对照").evaluate((el) => (el.closest("details").open = true));
    await p.getByText("同画面历史对照").click();
    await p.waitForURL(base + "history/");
    await p.locator("#shot").evaluate((el) => el.decode());
    assert.equal(await p.locator("polyline").count(), 2);
    assert.deepEqual(errors, []);
    console.log(
      "Subpath, all eight embedded games, koi desktop and touch scoring, pause, restart, history and offline-only requests OK."
    );
  } finally {
    await b.close();
    server.close();
  }
})().catch((err) => {
  console.error(err.message.slice(0, 420));
  process.exitCode = 1;
});
