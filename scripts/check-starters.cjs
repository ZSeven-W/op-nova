// Build actual edited games. Exercise H5 and a local, offline wx host in Chrome.
"use strict";
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const { pathToFileURL } = require("node:url");
const assert = require("node:assert/strict");
const { chromium } = require("playwright-core");
const binary = path.resolve(process.argv[2] || "target/release/op-nova");
const chrome =
  process.env.CHROME_BIN ||
  (process.platform === "darwin"
    ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
    : "/usr/bin/google-chrome");

function call(root, project, method, args) {
  return JSON.parse(
    execFileSync(binary, ["--project", project, method, JSON.stringify(args)], {
      env: { ...process.env, OP_NOVA_HOME: path.join(root, "settings"), OP_NOVA_LANG: "zh-CN" },
      timeout: 30000,
    })
  );
}

async function replay(browser, root, folder, idea, dimension, wx, goal = 3, seconds) {
  const page = await browser.newPage({ viewport: { width: 640, height: 360 }, hasTouch: true });
  const errors = [];
  page.on("pageerror", (err) => errors.push(err.message));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  await page.route(/^https?:/, (r) => {
    errors.push(r.request().url());
    return r.abort();
  });
  await page.addInitScript(() => {
    window.requestAnimationFrame = (fn) => (window.advance = fn);
    window.words = [];
    // Observe the visible countdown arc without changing the game state.
    const arc = CanvasRenderingContext2D.prototype.arc;
    CanvasRenderingContext2D.prototype.arc = function (x, y, radius, start, end, ...rest) {
      if (radius === 49 && start < 0) window.remaining = (end - start) / (Math.PI * 2);
      return arc.call(this, x, y, radius, start, end, ...rest);
    };
    const draw = CanvasRenderingContext2D.prototype.fillText;
    CanvasRenderingContext2D.prototype.fillText = function (text, ...args) {
      window.words.push(text);
      return draw.call(this, text, ...args);
    };
  });
  if (wx) {
    const host = path.join(root, "host.html");
    fs.writeFileSync(host, "<!doctype html><style>*{margin:0}</style><body></body>");
    await page.goto(pathToFileURL(host).href);
    await page.evaluate(
      (dir) => {
        let first = true;
        window.wx = {
          createCanvas() {
            const c = document.createElement("canvas");
            if (first) {
              c.id = "play";
              document.body.appendChild(c);
              first = false;
            }
            return c;
          },
          createImage() {
            const im = new Image();
            Object.defineProperty(im, "src", {
              set(s) {
                im.setAttribute("src", dir + s);
              },
            });
            return im;
          },
          getWindowInfo: () => ({ windowWidth: 640, windowHeight: 360, pixelRatio: 1 }),
          onShow() {},
          onHide() {},
          onTouchStart(fn) {
            window.tap = fn;
          },
          onTouchMove(fn) {
            window.drag = fn;
          },
          onTouchEnd(fn) {
            window.lift = fn;
          },
          showModal(o) {
            throw new Error(o.content);
          },
        };
        window.require = () => window.NovaRuntime;
      },
      pathToFileURL(folder).href + "/"
    );
    for (const src of ["runtime.js", "game.js"]) await page.addScriptTag({ path: path.join(folder, src) });
  } else await page.goto(pathToFileURL(path.join(folder, "index.html")).href);
  await page
    .waitForFunction(() => window.advance, null, { polling: 50, timeout: 10000 })
    .catch(() => {
      throw Error(errors.join(",") || "game did not start");
    });
  const tick = (frames) =>
    page.evaluate((n) => {
      for (let k = 0; k < n; k++) {
        window.words = [];
        window.stepNo = (window.stepNo || 0) + 1;
        window.advance(window.stepNo * 40);
      }
      return window.words;
    }, frames);
  const words = await tick(1);
  assert(words.includes("0 / " + goal), JSON.stringify([words, errors]));
  if (idea === 0) assert(words.includes("护盾"), JSON.stringify(words));
  if (idea === 2) assert(words.includes("声呐"), JSON.stringify(words));
  if (seconds) {
    const a = await page.evaluate(() => window.remaining);
    await tick(1);
    const b = await page.evaluate(() => window.remaining);
    assert(Math.abs(0.04 / (a - b) - seconds) < 0.01, JSON.stringify({ a, b, seconds }));
  }
  const [x, y] = [
    [530, 265],
    [425, 114],
    [159, 143],
    [320, 276],
  ][idea];
  const touch = async (phase) => {
    if (wx)
      await page.evaluate(
        ({ phase, x, y }) => window[phase]({ changedTouches: [{ identifier: 0, clientX: x, clientY: y }] }),
        { phase, x, y }
      );
    else if (phase === "tap") {
      await page.mouse.move(x, y);
      await page.mouse.down();
    } else if (phase === "lift") await page.mouse.up();
    else await page.mouse.move(x + 1, y);
  };
  await touch("tap");
  await touch("drag");
  await tick(3);
  if (idea === 0) await touch("lift");
  const after = await tick([15, 16, 16, 42][idea]);
  if (idea !== 0) await touch("lift");
  assert(after.includes("1 / " + goal), JSON.stringify([idea, wx, after, errors]));
  if (process.env.OP_NOVA_QA)
    await page.screenshot({
      path: path.join(
        process.env.OP_NOVA_QA,
        "game-" + idea + "-" + dimension + "-" + (wx ? "wx" : "h5") + (seconds ? "-" + seconds : "") + ".png"
      ),
    });
  assert.deepEqual(errors, []);
  await page.close();
}

(async () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "nova-starter-"));
  const browser = await chromium.launch({
    executablePath: chrome,
    headless: true,
    args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--disable-background-networking"],
  });
  try {
    for (const dimension of ["2D", "3D"])
      for (let idea = 0; idea < 4; idea++) {
        const { project } = call(root, path.join(root, "studio"), "game", {
          op: "starter",
          idea,
          dimension,
        });
        call(root, project, "game", { op: "tune", values: { goal: 3, speed: 8, lives: 9 } });
        if (idea === 2) {
          const draft = (action, options) => call(root, project, "game", { op: "draft", action, ...options });
          const { revision } = draft("start");
          const d = draft("edit", {
            revision,
            values: { goal: 4 },
            patch: {
              edits: [
                { before: "timer = 6,", after: "timer = 8," },
                { before: "timer = 6;", after: "timer = 8;" },
                { before: "(tau * timer) / 6", after: "(tau * timer) / 8" },
              ],
            },
          });
          const sample = draft("export", { revision: d.revision });
          const original = call(root, project, "package", { target: "web" });
          assert.equal(sample.edition, "draft");
          assert.equal(original.edition, "original");
          await replay(browser, root, sample.folder, idea, dimension, false, 4, 8);
          await replay(browser, root, original.folder, idea, dimension, false, 3, 6);
          console.log(dimension, "draft 8 s, original 6 s, both earned first point");
          // Leave the draft open. Both platform builds below must still use the original.
        }
        for (const target of ["xiaohongshu", "wxgame"]) {
          const { folder } = call(root, project, "publish", { op: "prepare", target });
          await replay(browser, root, folder, idea, dimension, target === "wxgame");
          console.log(idea, dimension, target, "target 3, first point earned");
        }
      }
  } finally {
    await browser.close();
    fs.rmSync(root, { recursive: true, force: true });
  }
})().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
