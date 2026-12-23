// Offline verification of the Mini Program entry point, including button handlers.
const fs=require("node:fs");
const vm=require("node:vm");
const assert=require("node:assert/strict");
const runtime=require("../native/runtime.js");
const rules=require("../examples/orbital-defense/battle.json");
const moves=require("../examples/orbital-defense/solution.json").solution;
const project={rules,refs:[0,1,2,2,2],files:[{url:"sky"},{url:"ally"},{url:"rival"}]};
let page;
vm.runInNewContext(fs.readFileSync("native/wechat/play.js","utf8"),{
  require: name=>name.endsWith("runtime.js")?runtime:project,
  Page: registered=>{page=registered;}
});
page.setData=(data,cb)=>{Object.assign(page.data,data);cb();};
page.onLoad();
const tap=n=>page.action({currentTarget:{dataset:{slot:n-1}}});
tap(3);
assert.equal(page.data.turn,1);
moves.forEach(tap);
assert.equal(page.data.hp,33);
assert.equal(page.data.turn,11);
assert.equal(page.data.outcome,1);
page.restart();
assert.equal(page.data.hp,110);
for(let n=0;n<18;n++)tap(2);
assert.equal(page.data.outcome,-1);
console.log("WeChat offline page registered; win, reset, loss and energy checks passed.");
