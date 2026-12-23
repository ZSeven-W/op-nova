// Replay a known solution and a losing route without needing browser or WeChat credentials.
const fs=require("node:fs"), vm=require("node:vm"), path=require("node:path");
const assert=require("node:assert/strict");
const dir=path.resolve(process.argv[2]);
const moves=require("../examples/orbital-defense/solution.json").solution;
for (const mode of ["2D","3D","Gallery"]){
  for(const target of ["Web","WeChat"]){
    const root=path.join(dir,"Orbital-Defense-"+mode+"-"+target);
    const project=target==="Web"?(()=>{const ctx={window:{}};vm.runInNewContext(fs.readFileSync(path.join(root,"project.js"),"utf8"),ctx);return ctx.window.OP_PROJECT;})():require(path.join(root,"project.js"));
    const rt=require(path.join(root,"runtime.js"));
    const game=rt.game(project), start=game.view();
    for(const file of project.files){
      if(file.url){
        if(target==="Web")assert(file.url.startsWith("data:image/"));
        else assert(fs.existsSync(path.join(root,file.url)));
      }else{
        assert(file.mesh.parts.length);
        for(const [shape] of file.mesh.parts) assert(project.shapes[shape].length);
      }
    }
    if(target==="WeChat"){
      const conf=require(path.join(root,"project.config.json"));
      assert.equal(conf.compileType,"miniprogram");
      for (const page of require(path.join(root,"app.json")).pages)
        for(const ext of ["js","wxml","json","wxss"]) assert(fs.existsSync(path.join(root,page+"."+ext)));
      let registered;
      vm.runInNewContext(fs.readFileSync(path.join(root,"pages/play/play.js"),"utf8"),{
        require:id=>id.endsWith("runtime.js")?rt:project,
        Page:config=>{registered=config;}
      });
      registered.setData=(v,done)=>{Object.assign(registered.data,v);done();};
      registered.onLoad();
      if(start.battle){
        for(const move of moves)registered.action({currentTarget:{dataset:{slot:move-1}}});
        assert.equal(registered.data.outcome,1);assert.equal(registered.data.hp,33);
        registered.restart();assert.equal(registered.data.turn,1);
      }
    }
    if(!start.battle){assert.equal(game.play(1).page,2);assert.equal(game.play(-1).page,1);}
    else{
      assert.equal(game.play(2).turn,1);
      for (const move of moves)game.play(move-1);
      const won=game.view();
      assert.equal(won.outcome,1);assert.equal(won.turn,11);assert.equal(won.hp,33);
      game.reset();for(let n=0;n<18;n++)game.play(1);assert.equal(game.view().outcome,-1);
    }
    console.log(target,mode,"OK");
  }
}
