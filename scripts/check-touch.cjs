// Exercise real Nova Web and WeChat packages with two fingers, without a
// network, a platform account, or access to the engine's internal input state.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const { execFileSync } = require("node:child_process");
const { chromium } = require("playwright-core");

const bin = path.resolve(process.argv[2] || "target/release/op-nova");
const browserPath = process.env.CHROME_BIN || (process.platform === "darwin" ?
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" : "/usr/bin/google-chrome");
const root = fs.mkdtempSync(path.join(os.tmpdir(), "nova-touch-"));
const qa = process.env.OP_NOVA_QA;
const env = { ...process.env, OP_NOVA_HOME: path.join(root, "settings"), OP_NOVA_LANG: "en" };
function call(project, name, args) {
  return JSON.parse(execFileSync(bin, ["--project", project, name, JSON.stringify(args)], { env, timeout: 30000 }));
}

// Only ordinary script inputs and the on-screen diagnostic text are used.
function frame(dt, i, g) {
  const k = i.down;
  const x = (k.d ? 1 : 0) - (k.a ? 1 : 0), y = (k.s ? 1 : 0) - (k.w ? 1 : 0);
  g.rect(0, 0, g.width, g.height, "#172533");
  g.text([x, y, !!k.space, !!i.hit.space, !!k.shift].join("/"), g.width / 2, g.height / 2, 26, "#eefffb");
}

function fixture(target, portrait, variant) {
  const dir = fs.mkdtempSync(path.join(root, "game-"));
  const brief = "test controller";
  const explicit = variant === "fixed" ? 'frame.touch={stick:"wasd",buttons:["space","shift"]};' : "";
  const disabled = variant === "disabled" ? "frame.touch=false;" : "";
  const code = frame.toString() + "\n" + explicit + disabled;
  const game = { kind: "script", goal: "test", controls: "WASD", portrait, systems: ["move"], code };
  const tasks = [{ name: "art", kind: "image", role: "background", brief: "test" }];
  fs.writeFileSync(path.join(dir, "game.md"), brief);
  fs.writeFileSync(path.join(dir, "plan.json"), JSON.stringify({
    source: brief, dimension: "2D", plan: { title: "Nova", pitch: "Input", tasks, game },
  }));
  return call(dir, "package", { target }).folder;
}

async function open(browser, folder, width, height, wx) {
  const page = await browser.newPage({ viewport: { width, height }, hasTouch: true, isMobile: true });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.route(/^https?:/, (r) => { errors.push(r.request().url()); return r.abort(); });
  await page.addInitScript(() => {
    window.requestAnimationFrame = (fn) => window.advance = fn;
    const draw = CanvasRenderingContext2D.prototype.fillText;
    CanvasRenderingContext2D.prototype.fillText = function(s, ...args) {
      window.words.push(s);
      return draw.call(this, s, ...args);
    };
  });
  if (wx) {
    const host = path.join(root, "wx.html");
    fs.writeFileSync(host, '<!doctype html><meta name="viewport" content="width=device-width"><style>body{margin:0}</style><body></body>');
    await page.goto(pathToFileURL(host).href);
    await page.evaluate(([width, height]) => {
      window.wx = {
        createCanvas() {
          const canvas = document.createElement("canvas");
          document.body.appendChild(canvas);
          return canvas;
        },
        getWindowInfo: () => ({ windowWidth: width, windowHeight: height, pixelRatio: 1 }),
        onTouchStart(fn) { window.touchStart = fn; },
        onTouchMove(fn) { window.touchMove = fn; },
        onTouchEnd(fn) { window.touchEnd = fn; },
        onTouchCancel(fn) { window.touchCancel = fn; },
        onShow(fn) { window.resume = fn; },
        onHide(fn) { window.suspend = fn; },
        onWindowResize(fn) { window.resizeGame = fn; },
        showModal(err) { throw Error(err.content); },
      };
      window.require = () => window.NovaRuntime;
    }, [width, height]);
    for (const file of ["runtime.js", "game.js"]) await page.addScriptTag({ path: path.join(folder, file) });
  } else {
    await page.goto(pathToFileURL(path.join(folder, "index.html")).href);
  }
  await page.waitForFunction(() => window.advance, null, { polling: 20, timeout: 10000 }).catch(async(e)=>{
    throw new Error(JSON.stringify([String(e), errors, await page.locator("body").innerText()]));
  });
  const tick = () => page.evaluate(() => {
    window.words = [];
    window.step = (window.step || 0) + 16;
    window.advance(window.step);
    return window.words;
  });
  const cdp = wx ? null : await page.context().newCDPSession(page);
  const fingers = new Map();
  async function send(type, points) {
    if (wx) {
      await page.evaluate(([type, points]) => {
        window[type]({ changedTouches: points.map(({id,x,y}) => ({identifier:id, clientX:x, clientY:y})) });
      }, [type, points]);
    } else {
      for (const point of points) {
        if (type === "touchEnd" || type === "touchCancel") fingers.delete(point.id);
        else fingers.set(point.id, point);
      }
      const touchPoints = type === "touchEnd" ? points : [...fingers.values()];
      await cdp.send("Input.dispatchTouchEvent", { type, touchPoints });
    }
  }
  const close = async () => { assert.deepEqual(errors, []); await page.close(); };
  return { tick, send, close, page };
}
async function controls(browser, target, portrait, variant) {
  const wx = target === "wxgame", width = portrait ? 390 : 844, height = portrait ? 844 : 390;
  const runner = await open(browser, fixture(target, portrait, variant), width, height, wx);
  const { page, tick, send } = runner;
  const idle = "0/0/false/false/false";
  const left = { id: 1, x: 48, y: height - 77 };
  const right = { id: 1, x: 107, y: height - 77 };
  const action = { id: 2, x: width - 54, y: height - 55 };
  const toggle = { id: 3, x: width - 29, y: 26 };
  const initial = await tick();
  assert.equal(initial[0], idle);
  if (variant === "disabled") {
    assert.equal(initial.length, 1);
    await send("touchStart", [left]);
    assert.equal((await tick())[0], idle);
    await send("touchEnd", [left]);
    await runner.close();
    return;
  }
  assert(initial.includes("SPACE") && initial.includes("SHIFT"), JSON.stringify(initial));
  await send("touchStart", [left]);
  assert.equal((await tick())[0], "-1/0/false/false/false");
  await send("touchStart", [action]);
  assert.equal((await tick())[0], "-1/0/true/true/false");
  assert.equal((await tick())[0], "-1/0/true/false/false");
  await send("touchMove", [right]);
  assert.equal((await tick())[0], "1/0/true/false/false");
  if (qa) await page.screenshot({path:path.join(qa, "keys-" + target + (portrait ? "-portrait" : "") + ".png")});
  await send("touchEnd", [action]);
  assert.equal((await tick())[0], "1/0/false/false/false");
  await send("touchEnd", [right]);
  assert.equal((await tick())[0], idle);
  await send("touchStart", [left, action]);
  assert.equal((await tick())[0], "-1/0/true/true/false");
  if (wx) {
    await send("touchCancel", [left]);
    assert.equal((await tick())[0], "0/0/true/false/false");
    await page.evaluate(() => { window.suspend(); window.resume(); });
  } else {
    await page.evaluate(() => window.dispatchEvent(new Event("blur")));
    await send("touchCancel", [left, action]);
  }
  assert.equal((await tick())[0], idle);
  // A cancelled contact must not leave an edge-triggered skill queued.
  await send("touchStart", [action]);
  await send("touchCancel", [action]);
  assert.equal((await tick())[0], idle);
  await send("touchStart", [toggle]);
  await send("touchEnd", [toggle]);
  assert.deepEqual(await tick(), [idle]);
  await send("touchStart", [left]);
  await send("touchEnd", [left]);
  assert.deepEqual(await tick(), [idle]);
  if (!wx) {
    await page.keyboard.down("d");
    assert.deepEqual(await tick(), ["1/0/false/false/false"]);
    await page.keyboard.up("d");
    assert.deepEqual(await tick(), [idle]);
  }
  await runner.close();
  console.log(target, portrait ? "portrait" : "landscape", variant, "hold, trigger, release, cancel and hide OK");
}

(async () => {
  const browser = await chromium.launch({ executablePath: browserPath, headless: true,
    args: ["--disable-background-networking", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
  try {
    for (const target of ["web", "wxgame"]) {
      await controls(browser, target, false, "auto");
      await controls(browser, target, true, "fixed");
      await controls(browser, target, true, "disabled");
    }
  } finally {
    await browser.close();
    fs.rmSync(root, {recursive:true,force:true});
  }
})().catch((err) => { console.error(err); process.exitCode = 1; });
