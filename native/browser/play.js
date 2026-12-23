"use strict";
const byId=id=>document.getElementById(id);
const project=window.OP_PROJECT;
const game=window.ForgeRuntime.game(project);
const set=(id,s)=>{byId(id).textContent=s;};
const fail=e=>{byId("error").hidden=false;set("error",e.message);};
const decode=s=>Uint8Array.from(atob(s),ch=>ch.charCodeAt(0)).buffer;
const units=[0,1].map(i=>{
  const el=byId("u"+i), img=el.querySelector("img"), canvas=el.querySelector("canvas");
  let gfx,angle=0,last,file;
  function paint(){
    if(file==null||project.files[file].url)return;
    try{
      const size=Math.min(1600,Math.max(1,Math.round(el.clientWidth*Math.min(2,window.devicePixelRatio||1))));
      if(canvas.width!==size)canvas.width=canvas.height=size;
      if(!gfx)gfx=ForgeRuntime.renderer(canvas,project,decode);
      gfx.draw(file,angle);
    }catch(e){fail(e);}
  }
  canvas.onpointerdown=e=>{last=e.clientX;canvas.setPointerCapture(e.pointerId);};
  canvas.onpointermove=e=>{if(last!=null){angle+=(e.clientX-last)*.014;last=e.clientX;paint();}};
  canvas.onpointerup=canvas.onlostpointercapture=()=>{last=null;};
  canvas.onwebglcontextlost=e=>{e.preventDefault();gfx=null;};
  canvas.onwebglcontextrestored=paint;
  new ResizeObserver(paint).observe(el);
  return id=>{
    if(file===id)return;
    file=id;angle=project.rules?(i?-.74:.74):-.43;
    const data=project.files[id];el.hidden=false;img.hidden=!data.url;canvas.hidden=!!data.url;
    if(data.url){img.src=data.url;img.alt=data.name;}else paint();
  };
});
document.title=project.title;set("title",project.title);
function button(id,headline,caption,fn,disabled){
  const b=document.createElement("button");b.id=id;b.disabled=!!disabled;b.onclick=fn;
  const t=document.createElement("strong");t.textContent=headline;b.appendChild(t);
  if(caption){const detail=document.createElement("small");const pair=caption.split("    ");
    detail.textContent=pair[0];b.appendChild(detail);
    if(pair[1]){const energy=document.createElement("small");energy.textContent=pair[1];b.appendChild(energy);}}
  byId("buttons").appendChild(b);
}
function show(s) {
  byId("buttons").replaceChildren();set("report",s.report||"");
  if(!s.battle){
    byId("game").classList.add("gallery");byId("vitals").hidden=byId("u1").hidden=byId("reset").hidden=true;
    set("eyebrow",s.page+" / "+s.count);units[0](s.file);set("state",s.name);
    button("prev","‹ 上一件","",()=>act(-1));button("next","下一件 ›","",()=>act(1));return;
  }
  byId("game").style.backgroundImage='linear-gradient(#060919a8,transparent 52%,#090d22e6),url("'+project.files[s.sky].url+'")';
  set("eyebrow","第 "+s.wave+" / "+s.count+" 波     ·     回合 "+s.turn+" / "+s.turns);
  set("hero",s.hero);set("enemy",s.enemyName);set("leftHP",s.hp+" / "+s.maxHp);set("rightHP",s.enemy+" / "+s.maxEnemy);
  byId("hbar").style.width=s.hpBar+"%";byId("ebar").style.width=s.enemyBar+"%";
  units[0](s.units[0]);units[1](s.units[1]);
  if(s.outcome){
    set("state",s.outcome===1?"战斗胜利":"防线失守");button("again","再战一局","",reset);return;
  }
  set("state","能量 "+s.energy+" / 5    ·    敌方下击 "+s.threat);
  s.cards.forEach(c=>button("skill"+(c.id+1),(c.id+1)+"   "+c.name,(innerWidth<=760?c.compact:c.stats)+"    能量 "+c.energy,()=>act(c.id),c.locked));
}
function act(id){
  const old=game.view();
  if(old.battle&&(old.outcome||!old.cards[id]||old.cards[id].locked))return;
  show(game.play(id));
  if(old.battle&&!matchMedia("(prefers-reduced-motion: reduce)").matches){
    byId("u0").animate([{transform:"translateX(0)"},{transform:"translateX(14%)"},{transform:"translateX(0)"}],{duration:235});
    byId("u1").animate([{filter:"brightness(1)"},{filter:"brightness(1.8)"},{filter:"brightness(1)"}],{delay:100,duration:230});
  }
}
function reset(){show(game.reset());}
byId("reset").onclick=reset;
window.addEventListener("keydown",e=>{
  if(e.repeat||e.metaKey||e.ctrlKey||e.altKey)return;
  if(project.rules&&/^[123]$/.test(e.key))act(Number(e.key)-1);
  if(!project.rules&&["ArrowLeft","ArrowRight"].includes(e.key))act(e.key==="ArrowLeft"?-1:1);
  if(e.key.toLowerCase()==="r")reset();
});
show(game.view());
