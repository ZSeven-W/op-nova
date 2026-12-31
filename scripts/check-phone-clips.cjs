// Exercise the opt-in visual feedback controls and then open the standalone
// report after the playtest listener has stopped.
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const { pathToFileURL } = require("node:url");
const qa = process.env.OP_NOVA_QA;
const click = (page, selector) => page.locator(selector).dispatchEvent("click");
const done = (page) => page.waitForFunction(
  () => document.querySelector("output").textContent === "已发送", null, {polling:20});
const mark = (page, x, y) => page.locator("#frame-preview img").evaluate(async (img, point) => {
  await img.decode();
  const r = img.getBoundingClientRect();
  img.dispatchEvent(new MouseEvent("click", {bubbles:true, clientX:r.left+r.width*point.x, clientY:r.top+r.height*point.y}));
}, {x,y});
const resume = (page, selector) => page.evaluate((id) => new Promise((resolve) => {
  document.getElementById("nova-note").addEventListener("close", () => resolve(true), { once:true });
  document.querySelector(id).click();
}), selector);

async function attachments(page, tick, event, dim) {
  const sent = [];
  page.on("request", (r) => {
    if (r.method() !== "POST") return;
    const route = new URL(r.url()).pathname.split("/").pop();
    sent.push(route);
    if (qa && route === "clip") {
      fs.writeFileSync(path.join(qa, dim + "-evidence-" + sent.length + ".json"), r.postDataBuffer());
    }
  });
  await click(page, "#nova-feedback");
  await click(page, "#add-frame");
  assert(await page.isVisible("#frame-preview"));
  await click(page, "#clear-media");
  assert(!await page.isVisible("#frame-preview"));
  assert.deepEqual(sent, []);
  await click(page, "#add-frame");
  await mark(page, 0.72, 0.47);
  assert.equal(await page.locator("#frame-preview img").evaluate((img)=>img.naturalWidth),960);
  await page.fill("#nova-note textarea", "这里有点挡视野。");
  if (qa) await page.screenshot({path: path.join(qa,dim+"-still.png")});
  await click(page, "#submit");
  const shot = await event("feedback");
  assert.equal(shot.clip.frames, 1);
  assert.equal(shot.clip.duration_ms, 0);
  assert(Math.abs(shot.clip.mark.x-720)<12 && Math.abs(shot.clip.mark.y-470)<12);
  await done(page);
  assert.deepEqual(sent, ["clip"]);
  await page.fill("#nova-note textarea","松开摇杆后转向有点急。");
  await resume(page, "#record");
  assert(await page.locator("#nova-feedback").evaluate(e=>e.classList.contains("recording")));
  await tick(1);
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Input.dispatchTouchEvent",{type:"touchStart",touchPoints:[{x:462,y:190,id:8}]});
  await tick(12);
  await cdp.send("Input.dispatchTouchEvent",{type:"touchEnd",touchPoints:[]});
  if (dim === "2D") await tick(108); // auto-stop at 6 s
  else await click(page, "#nova-feedback"); // early stop
  await page.waitForFunction(()=>document.getElementById("nova-note").open, null, {polling:20});
  assert.equal(await page.inputValue("#nova-note textarea"), "松开摇杆后转向有点急。");
  assert.deepEqual(sent, ["clip"]);
  await page.locator(".clip input").evaluate((el)=>{el.value="2";el.dispatchEvent(new Event("input"));});
  await mark(page,0.4,0.61);
  assert.equal(await page.locator("#frame-preview img").evaluate((img)=>img.naturalWidth),480);
  if (qa) await page.screenshot({path:path.join(qa,dim+"-marked.png")});
  await click(page, "#submit");
  const note = await event("feedback");
  assert.equal(note.text,"松开摇杆后转向有点急。");
  assert.equal(note.clip.mark.frame,2);
  assert(note.clip.frames >= 5 && note.clip.frames <= 50);
  assert.equal(note.clip.duration_ms,dim === "2D"?6000:600);
  assert.deepEqual(sent, ["clip","clip"]);
  await done(page);
  await resume(page, "#back");
  return note;
}

async function report(browser, data, project, dim, note) {
  assert.equal(data.count,3);
  assert.equal(path.dirname(data.path),path.join(project,"Reviews"));
  const html=fs.readFileSync(data.path,"utf8");
  if(qa)fs.copyFileSync(data.path,path.join(qa,dim+"-playtest.html"));
  assert(!html.includes("http://127.") && !html.includes("plan.json") && !html.includes("game.js"));
  const page=await browser.newPage({viewport:{width:1120,height:900}});
  const errors=[];
  page.on("pageerror",e=>errors.push(e.message));
  await page.route(/^https?:/,(r)=>{errors.push(r.request().url());return r.abort()});
  await page.goto(pathToFileURL(data.path).href);
  await page.evaluate(()=>Promise.all(Array.from(document.images,i=>i.decode())));
  assert.equal(await page.locator("article").count(),3);
  assert.equal(await page.locator("article.media").count(),2);
  assert.equal(await page.locator("figure i:visible").count(),2);
  const last=page.locator("article").last();
  assert((await last.locator("p").innerText()).includes(note.text));
  assert.equal(await last.locator("input").inputValue(),"2");
  const savedImage=await last.locator("img").getAttribute("src");
  await last.locator("button").nth(1).click();
  assert.equal(await last.locator("input").inputValue(),"1");
  assert.notEqual(await last.locator("img").getAttribute("src"),savedImage);
  assert(!await last.locator("figure i").isVisible());
  await last.locator(".jump").click();
  assert.equal(await last.locator("img").getAttribute("src"),savedImage);
  await last.locator("button").first().click();
  await page.waitForFunction(()=>Number(document.querySelector("input").value)>2,null,{timeout:4000});
  if(qa) await page.screenshot({path:path.join(qa,dim+"-report.png"),fullPage:true});
  assert.deepEqual(errors,[]);
  await page.close();
  console.log(dim, "verified screenshot, "+note.clip.frames+" frames, timestamp, marker and offline report");
}
async function portrait(browser, root, bin, env, receive) {
  const project = path.join(root, "tall");
  fs.mkdirSync(project);
  const title = "北星";
  const game = {
    kind:"script", portrait:true, goal:"Find the circle", controls:"Tap", systems:["touch"],
    code:'function frame(dt,i,g){g.gradient(0,0,720,1280,"#233557","#0e1e35");g.circle(360,320,88,"#75efc7");g.text("1 / 3",360,780,36,"#fff");}'
  };
  fs.writeFileSync(path.join(project,"game.md"),title);
  fs.writeFileSync(path.join(project,"plan.json"), JSON.stringify({
    source:title, dimension:"2D", plan:{title,pitch:title,game,
      tasks:[{role:"background",kind:"image",name:"cover",brief:"sea"}]}
  }));
  const child = require("node:child_process").spawn(bin,["--project",project,"playtest","--save-feedback"],{
    env:{...env, OP_NOVA_LANG:"en"},stdio:["pipe","pipe","inherit"]
  });
  const stopped = require("node:events").once(child,"exit");
  const events = require("node:readline").createInterface({input:child.stdout});
  const stream = events[Symbol.asyncIterator]();
  const page = await browser.newPage({viewport:{width:390,height:844},isMobile:true,hasTouch:true});
  const errors = [];
  page.on("pageerror",e=>errors.push(e.message));
  try {
    const {url} = await receive(stream,"started");
    assert.equal(new URL(url).hostname,"127.0.0.1");
    await page.route(/^https?:/,(r)=>{
      if(r.request().url().startsWith(url)) return r.continue();
      errors.push(r.request().url()); return r.abort();
    });
    await page.goto(url);
    await receive(stream,"ready");
    await page.tap("#nova-feedback");
    await page.tap("#add-frame");
    const img=page.locator("#frame-preview img");
    await img.evaluate((i)=>i.decode());
    assert.deepEqual(await img.evaluate(i=>[i.naturalWidth,i.naturalHeight]),[540,960]);
    await mark(page,0.5,0.25);
    await mark(page,0.5,0.25);
    assert(!await page.locator("#frame-preview i").isVisible());
    await mark(page,0.5,0.25);
    const text="Rotate the marker "+ "✓".repeat(162);
    assert.equal(text.length,180);
    await page.fill("textarea",text);
    if(qa)await page.screenshot({path:path.join(qa,"portrait-note.png")});
    await page.tap("#submit");
    const result=await receive(stream,"feedback");
    assert.equal(result.text,text);
    assert.equal(result.clip.frames,1);
    assert(Math.abs(result.clip.mark.x-500)<12 && Math.abs(result.clip.mark.y-250)<12);
    await page.waitForFunction(()=>document.querySelector("output").textContent==="Sent");
    child.stdin.end("stop\n");
    const saved=await receive(stream,"report");
    await receive(stream,"stopped");
    assert.equal((await stopped)[0],0);
    await page.goto(pathToFileURL(saved.path).href);
    await page.locator("figure img").evaluate(i=>i.decode());
    assert.equal(await page.locator("article").count(),1);
    assert((await page.locator("article p").innerText()).includes("720×1280"));
    assert.equal(await page.locator("input").count(),0);
    assert.deepEqual(errors,[]);
    console.log("portrait still, marker removal, English form, full-length note and offline report OK");
  } finally {
    events.close();
    if(child.exitCode===null) child.kill();
    await page.close();
  }
}
module.exports={attachments,report,portrait};
