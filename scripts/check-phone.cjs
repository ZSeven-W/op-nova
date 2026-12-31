// Play the temporary site in a phone viewport. Only the loopback interface
// is used. Regular Web and platform artifacts never include these endpoints.
"use strict";
const assert = require("node:assert/strict");
const clips = require("./check-phone-clips.cjs");
const { spawn, execFileSync } = require("node:child_process");
const { once } = require("node:events");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const readline = require("node:readline");
const { chromium } = require("playwright-core");
const chrome = process.env.CHROME_BIN || (process.platform === "darwin" ?
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" : "/usr/bin/google-chrome");
const bin = path.resolve(process.argv[2] || "target/release/op-nova");
const qa = process.env.OP_NOVA_QA;
const root = fs.mkdtempSync(path.join(os.tmpdir(), "nova-phone-"));
const env = { ...process.env, OP_NOVA_HOME: path.join(root, "settings"), OP_NOVA_LANG: "zh-CN" };
function call(project, tool, args) {
  return JSON.parse(execFileSync(bin, ["--project", project, tool, JSON.stringify(args)], { env, timeout: 30000 }));
}
async function event(lines, name) {
  let timer;
  try {
    const { value, done } = await Promise.race([
      lines.next(),
      new Promise((_, reject) => { timer = setTimeout(() => reject(new Error("Timeout: " + name)), 30000); }),
    ]);
    assert(!done, name);
    const msg = JSON.parse(value);
    assert.equal(msg.event, name);
    return msg;
  } finally { clearTimeout(timer); }
}

async function session(browser, project, draft, dim) {
  const args = ["--project", project, "playtest"];
  if (draft) args.push("--draft", "--save-feedback");
  const child = spawn(bin, args, { env, stdio: ["pipe", "pipe", "inherit"] });
  const stopped = once(child, "exit");
  const input = readline.createInterface({ input: child.stdout });
  const lines = input[Symbol.asyncIterator]();
  let page;
  try {
    const start = await event(lines, "started");
    assert.equal(start.edition, draft ? "draft" : "original");
    assert(start.expires_in > 870 && start.expires_in <= 900);
    const url = new URL(start.url);
    assert.equal(url.hostname, "127.0.0.1");
    assert.match(url.pathname, /^\/[A-Za-z0-9_-]{22}\/$/);
    const load = (part, init) => fetch(new URL(part, url), init);
    for (const name of ["/", "/game.js", "plan.json", ".forge/game-draft.json", "game.md", "build.json"]) {
      assert.equal((await load(name)).status, 404, name);
    }
    const index = await load("");
    assert.equal(index.headers.get("cache-control"), "no-store");
    assert.equal(index.headers.get("referrer-policy"), "no-referrer");
    assert.match(await index.text(), /playtest\.js/);
    const script = await (await load("game.js")).text();
    assert(!script.includes("game-draft.json"));
    assert(script.includes('"goal":' + (draft ? 4 : 7)));
    const landscape = {width: 844, height: 390};
    const portrait = dim === "2D" && draft;
    const viewport = portrait ? {width: 390, height: 844} : landscape;
    page = await browser.newPage({ viewport, isMobile: true, hasTouch: true });
    const external = [], errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("console", (entry) => { if (entry.type() === "error") errors.push(entry.text()); });
    await page.route("**/*", (route) => {
      const u = route.request().url();
      if (u.startsWith(url.href)) return route.continue();
      external.push(u);
      return route.abort();
    });
    await page.addInitScript(() => {
      const text = CanvasRenderingContext2D.prototype.fillText;
      // Deterministic simulation also works with a software WebGL runner.
      // This only schedules frames. The actual game still receives CDP touches.
      window.score = "";
      window.actions = new Set();
      window.painted = 0;
      window.requestAnimationFrame = (cb) => { window.advance = cb; return 1; };
      let steps = 0;
      window.gameFrames = (n) => {
        for (let i = 0; i < n; i++) window.advance(++steps * 50);
        return { count: window.painted, score: window.score };
      };
      CanvasRenderingContext2D.prototype.fillText = function (label, ...args) {
        if (/^\d+ \/ \d+$/.test(label)) { window.score = label; window.painted++; }
        window.actions.add(label);
        return text.call(this, label, ...args);
      };
    });
    await page.goto(url.href);
    await page.waitForFunction(() => window.advance, null, {polling: 50, timeout: 30000});
    const tick = (n) => page.evaluate((frames) => window.gameFrames(frames), n);
    await tick(1);
    await event(lines, "ready");
    const expected = draft ? 4 : 7;
    assert.equal(await page.evaluate(() => window.score), "0 / " + expected);
    assert(await page.evaluate(() => window.actions.has("声呐") && !window.actions.has("SPACE")));
    assert(await page.evaluate(() => window.actions.has("拖动潜艇，轻点声呐寻找浮标")));
    if (portrait) {
      assert(await page.locator("#nova-landscape").isVisible());
      if (qa) await page.screenshot({path: path.join(qa, "welcome-portrait.png")});
      await page.setViewportSize(landscape);
      await page.waitForFunction(() => window.innerWidth === 844, null, { polling: 20 });
      await page.evaluate(() => window.dispatchEvent(new Event("resize")));
      assert(!(await page.locator("#nova-landscape").isVisible()));
      await tick(1);
    }
    if (qa) await page.screenshot({ path: path.join(qa, dim + "-" + start.edition + "-ready.png") });
    // Move to a buoy using a touch contact in the letterboxed viewport.
    const cdp = await page.context().newCDPSession(page);
    await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x: 248, y: 155, id: 1 }] });
    const score = await tick(21);
    assert.equal(score.score, "1 / " + expected, JSON.stringify([score, errors]));
    await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    await page.locator("#nova-feedback").dispatchEvent("click");
    assert(await page.locator("#nova-note").isVisible());
    assert.deepEqual(await tick(2), score, "the game must pause during feedback");
    const note = "小鱼转向有点快，希望靠近浮标时能慢下来。";
    assert(await page.isDisabled("#submit"));
    await page.locator("#nova-note textarea").fill(note, {timeout:10000});
    if (qa) await page.screenshot({path:path.join(qa, dim + "-" + start.edition + "-note.png")});
    await page.locator("#submit").dispatchEvent("click");
    const response = await event(lines, "feedback");
    assert.deepEqual(response, { event: "feedback", text:note });
    await page.waitForFunction(() => document.querySelector("output").textContent === "已发送", null, { polling:20 });
    // The browser schedules the close event after it clears the open flag.
    await page.evaluate(() => new Promise((resolve) => {
      document.getElementById("nova-note").addEventListener("close", () => resolve(true), { once: true });
      document.getElementById("back").click();
    }));
    const resumed = await tick(2);
    assert(resumed.count > score.count);
    assert.equal(resumed.score, score.score);
    // Press the resolved sonar action while the steering pointer is down.
    const sticks = [{x:111,y:313,id:3},{x:788,y:332,id:4}];
    await cdp.send("Input.dispatchTouchEvent",{type:"touchStart",touchPoints:sticks});
    const playing = await tick(3);
    assert.equal(playing.score, score.score);
    if (qa) await page.screenshot({path:path.join(qa,dim+"-"+start.edition+"-controls.png")});
    await cdp.send("Input.dispatchTouchEvent",{type:"touchEnd",touchPoints:[]});
    const evidence=draft ? await clips.attachments(page,tick,(name)=>event(lines,name),dim) : null;
    if(!draft) assert.equal(await page.locator("#record").count(),0);
    assert.deepEqual(external, []);
    assert.deepEqual(errors, []);
    child.stdin.end("stop\n");
    const report=draft?await event(lines,"report"):null;
    await event(lines, "stopped");
    assert.equal((await stopped)[0], 0);
    await assert.rejects(load("game.js"));
    if(draft)await clips.report(browser,report,project,dim,evidence);
    console.log(dim, start.edition, "rendered, scored, paused, feedback received, resumed, link closed");
  } finally {
    if (page) await page.close();
    input.close();
    if (child.exitCode === null) child.kill();
  }
}

(async () => {
  const browser = await chromium.launch({ executablePath: chrome, headless: true,
    args: ["--disable-background-networking", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
  try {
    await clips.portrait(browser,root,bin,env,event);
    for (const dim of ["3D","2D"]) {
      const {project} = call(root,"game",{op:"starter",idea:2,dimension:dim});
      const plan = path.join(project,"plan.json");
      const before = fs.readFileSync(plan);
      const game = (action, args = {}) => call(project,"game",{op:"draft",action,...args});
      const revision = game("start").revision;
      const changed = game("edit",{revision,values:{goal:4}});
      for (const draft of [false,true]) await session(browser,project,draft,dim);
      assert.deepEqual(game("status"),changed);
      assert.deepEqual(before,fs.readFileSync(plan));
      assert(!fs.existsSync(path.join(project,"Builds")));
      for (const bundle of [call(project,"package",{target:"web"}),game("export",{revision:changed.revision})]) {
        assert(!fs.readdirSync(bundle.folder).some((f)=>f.startsWith("playtest.")));
        const html=fs.readFileSync(path.join(bundle.folder,"index.html"),"utf8");
        assert(!html.includes("playtest.") && !html.includes("connect-src"));
        const script = fs.readFileSync(path.join(bundle.folder, "game.js"), "utf8");
        assert(!script.includes("captureTools") && !script.includes("X-Nova-Playtest"));
        assert(!script.includes("松开摇杆后转向有点急"));
      }
    }
  } finally {
    await browser.close();
    fs.rmSync(root,{recursive:true,force:true});
  }
})().catch((e) => { console.error(e); process.exitCode=1; });
