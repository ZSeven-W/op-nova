"use strict";
const { chromium }=require("playwright-core");
const assert=require("node:assert/strict");
const path=require("node:path");
const {pathToFileURL}=require("node:url");
const root=path.resolve(process.argv[2]||"out/platforms/expanded");
const moves=require("../examples/orbital-defense/solution.json").solution;
const chrome=process.env.CHROME_BIN||(process.platform==="darwin"?"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome":"/usr/bin/google-chrome");
(async()=>{
 const browser=await chromium.launch({executablePath:chrome,headless:true,args:["--use-angle=swiftshader","--enable-unsafe-swiftshader"]});
 try{
   for(const dim of ["3D","2D","Gallery"]){
     const errors=[],network=[];
     const tab=await browser.newPage({viewport:{width:1280,height:800}});
     tab.on("pageerror",err=>errors.push(err.message));
     tab.on("request",r=>{if(/^https?:/.test(r.url()))network.push(r.url());});
     await tab.goto(pathToFileURL(path.join(root,"Orbital-Defense-"+dim+"-Web/index.html")).href);
     await tab.waitForSelector("#buttons button",{timeout:5000});
     const check=async()=>{
       assert.equal(await tab.locator("#error").textContent(),"");
       assert.deepEqual(errors,[]);assert.deepEqual(network,[]);
       assert(await tab.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth));
     };
     await check();
     async function shot(key){await tab.screenshot({path:path.join(root,dim+"-"+key+".png")});}
     async function drawn(){
       const painted=await tab.evaluate(()=>[...document.querySelectorAll(".unit:not([hidden]) canvas:not([hidden])")].map(c=>{
         const gl=c.getContext("webgl"), buf=new Uint8Array(c.width*c.height*4);
         gl.readPixels(0,0,c.width,c.height,gl.RGBA,gl.UNSIGNED_BYTE,buf);
         let count=0;for(let i=3;i<buf.length;i+=4)if(buf[i])count++;return count;
       }));
       assert(painted.length>0&&painted.every(n=>n>1500),JSON.stringify(painted));
     }
     if(dim!=="2D")await drawn();await shot("desktop");
     if(dim==="Gallery"){
       await tab.locator("#next").click();
       assert(await tab.locator("#u0 img").isVisible());
       await tab.keyboard.press("ArrowLeft");await drawn();
     }else{
       assert(await tab.locator("#skill3").isDisabled());
       for(const [i,move] of moves.entries()){
         if(i%2)await tab.keyboard.press(String(move));else await tab.locator("#skill"+move).click({timeout:4000});
       }
       assert.equal(await tab.locator("#state").textContent(),"战斗胜利");
       assert.equal(await tab.locator("#leftHP").textContent(),"33 / 110");
       await tab.locator("#again").click();
       assert.equal(await tab.locator("#leftHP").textContent(),"110 / 110");
       await tab.setViewportSize({width:390,height:844});await tab.waitForTimeout(300);await shot("mobile");
       if(dim==="3D")await drawn();
       for(let i=0;i<18&&await tab.locator("#skill2").count();i++)await tab.keyboard.press("2");
       assert.equal(await tab.locator("#state").textContent(),"防线失守");
       await tab.keyboard.press("r");
     }
     await check();await tab.close();console.log(dim,"offline OK");
   }
 }finally{await browser.close();}
})().catch(err=>{console.error(err);process.exitCode=1;});
