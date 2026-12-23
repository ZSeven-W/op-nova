// Compare the browser / mini program state to the Rust simulator over many paths.
const runtime=require("../native/runtime.js"), assert=require("node:assert/strict");
const {execFileSync}=require("node:child_process");
const binary=process.argv[2]||"target/release/op-forge";
const path=require("node:path"), fs=require("node:fs"), os=require("node:os");
const root=fs.mkdtempSync(path.join(os.tmpdir(),"forge-logic-"));
try {
  const rules=require("../examples/orbital-defense/battle.json");
  fs.writeFileSync(path.join(root,"battle.json"),JSON.stringify(rules));
  for(let seed=1;seed<=32;seed++){
    const game=runtime.game({rules,refs:[0,1,2,3,4]}), actions=[];
    let x=seed,s=game.view();
    const limit=1+seed%rules.turns;
    while(!s.outcome && actions.length<limit){
      x=(Math.imul(1664525,x)+1013904223)>>>0;
      let card=x%3;
      while(s.cards[card].locked)card=(card+1)%3;
      actions.push(card+1);s=game.play(card);
    }
    const reply=JSON.parse(execFileSync(binary,["--project",root,"battle",JSON.stringify({op:"simulate",actions})],{encoding:"utf8"}));
    assert.equal(reply.outcome,s.outcome);
    for(const k of ["hp","enemy","energy"])assert.equal(reply.state[k],s[k]);
    assert.equal(reply.state.wave+1,s.wave);assert.equal(Math.min(reply.state.turn,rules.turns),s.turn);
  }
  console.log("32 portable runtime traces match the Rust simulator");
} finally { fs.rmSync(root,{recursive:true}); }
