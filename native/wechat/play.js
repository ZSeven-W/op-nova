const project=require("../../project.js");
const engine=require("../../runtime.js");

Page({
  data:{},
  onLoad(){
    this.game=engine.game(project); this.renderers={}; this.angle=-.5;
    this.display(this.game.view());
  },
  onReady(){this.ready=true;this.paint();},
  onShow(){if(this.ready)this.paint();},
  onUnload(){this.ready=false;Object.keys(this.renderers).forEach(k=>this.renderers[k].dispose());},
  display(v){
    this.screen=v;
    const ids=v.battle?v.units:[v.file];
    const urls=ids.map(i=>project.files[i].url||"");
    this.setData(Object.assign({},v,{urls,background:v.battle?project.files[v.sky].url:""}),()=>{if(this.ready)this.paint()});
  },
  paint(){
    const v=this.screen;
    const ids=v.battle?v.units:[v.file];
    ids.forEach((file,i)=>{
      if(project.files[file].url)return;
      const sel="#mesh"+i;
      this.createSelectorQuery().select(sel).fields({node:true,size:true}).exec(res=>{
        if(!this.ready||this.screen!==v)return;
        try{
          if(!res[0]||!res[0].node)throw new Error("此版本不支持 WebGL 画布");
          const node=res[0].node, dpr=Math.min(2,wx.getWindowInfo().pixelRatio);
          const side=Math.max(1,Math.round(res[0].width*dpr));
          if(node.width!==side||node.height!==side)node.width=node.height=side;
          if(!this.renderers[i])this.renderers[i]=engine.renderer(node,project,s=>wx.base64ToArrayBuffer(s));
          this.renderers[i].draw(file,v.battle?(i?-.74:.74):this.angle);
        }catch(e){this.setData({error:e.message});}
      });
    });
  },
  action(e){this.display(this.game.play(Number(e.currentTarget.dataset.slot)));},
  restart(){this.display(this.game.reset());},
  move(e){this.angle=-.5;this.display(this.game.play(Number(e.currentTarget.dataset.step)));},
  start(e){if(!this.screen.battle)this.last=e.touches[0].clientX;},
  drag(e){
    if(this.screen.battle||this.last==null)return;
    const x=e.touches[0].clientX;this.angle+=(x-this.last)*.013;this.last=x;this.paint();
  }
});
