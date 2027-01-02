// Restricted immediate-mode drawing surface. Coordinates are logical world units.
// Game state lives inside the project's closure and survives between frames.
(() => {
    "use strict";
    const encode = JSON.stringify, decode = JSON.parse;
    const output = [];
    const native = __NOVA_NATIVE__;
    const host = native ? globalThis.__nova_host : null;
    const webHost = !native && typeof __nova_web_host === "object" ? __nova_web_host : null;
    if (native) delete globalThis.__nova_host;
    let calls=0;
    let done = null;
    const emit = native
        ? host.emit
        : function(...parts) {
            if (++calls > 4096) throw new RangeError("Frame command budget exceeded");
            output.push(parts);
        };
    const art = new Set(__NOVA_ASSETS__);
    function ray(map, x, y, angle, far=40) {
        let dx = Math.cos(angle), dy = Math.sin(angle);
        let i = Math.floor(x), j = Math.floor(y);
        const sx = dx<0?-1:1, sy = dy<0?-1:1;
        dx = 1 / Math.max(1e-8,Math.abs(dx));
        dy = 1 / Math.max(1e-8,Math.abs(dy));
        let tx=(sx>0?i+1-x:x-i)*dx, ty=(sy>0?j+1-y:y-j)*dy;
        for (let n=0;n<128;n++) {
            const d=Math.min(tx,ty);
            if (d>=far) break;
            if (tx<ty) {i+=sx;tx+=dx;} else {j+=sy;ty+=dy;}
            if (!map[j] || map[j][i]===undefined || map[j][i]==='#') return d;
        }
        return far;
    }
    const params=Object.freeze(__NOVA_PARAMETERS__);
    function param(id,fallback=0) {
        return Object.prototype.hasOwnProperty.call(params,id)?params[id]:fallback;
    }
    // Earliest contact in a frame, using relative travel for moving targets.
    function sweepCircle(x,y,dx,dy,r,cx,cy,cr) {
        if(r<0||cr<0)return null;
        x-=cx;y-=cy;
        const c=x*x+y*y-(r+cr)*(r+cr);
        if(c<=0)return 0;
        const b=x*dx+y*dy,a=dx*dx+dy*dy;
        if(!a||b>=0)return null;
        const disc=b*b-a*c;
        if(disc<0)return null;
        const t=c/(-b+Math.sqrt(disc));
        return t<=1?t:null;
    }
    let cam;
    const W=__NOVA_W__, H=__NOVA_H__;
    function camera(x,y,z,tx,ty,tz,fov=60,height=0) {
        if(height>0) emit("camera",x,y,z,tx,ty,tz,fov,height);
        else emit("camera",x,y,z,tx,ty,tz,fov);
        if(webHost && webHost.audio) webHost.audio.setListener([x,y,z],[tx,ty,tz]);
        const unit=(x,y,z)=>{const d=Math.hypot(x,y,z)||1;return [x/d,y/d,z/d]};
        const cross=(a,b)=>unit(a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]);
        const f=unit(tx-x,ty-y,tz-z),r=cross(f,Math.abs(f[1])>.999?[0,0,-1]:[0,1,0]);
        cam={x,y,z,f,r,u:cross(r,f),ortho:height>0,lens:height>0 ? H/height : (H*.5)/Math.tan(Math.max(18,Math.min(110,fov))*Math.PI/360)};
    }
    function project(x,y,z){
        if(!cam)return {x:W*.5,y:H*.5,depth:0,scale:0};
        const dot=v=>(x-cam.x)*v[0]+(y-cam.y)*v[1]+(z-cam.z)*v[2];
        const depth=dot(cam.f),scale=cam.ortho?cam.lens:cam.lens/Math.max(.01,depth);
        return {x:W*.5+dot(cam.r)*scale,y:H*.5-dot(cam.u)*scale,depth,scale};
    }
    function unprojectY(sx,sy,planeY=0){
        if(!cam || !Number.isFinite(sx) || !Number.isFinite(sy) || !Number.isFinite(planeY))return null;
        const rx=(sx-W*.5)/cam.lens, ry=(H*.5-sy)/cam.lens;
        const ox=cam.r[0]*rx+cam.u[0]*ry,oy=cam.r[1]*rx+cam.u[1]*ry,oz=cam.r[2]*rx+cam.u[2]*ry;
        const dx=cam.f[0]+(cam.ortho?0:ox),dy=cam.f[1]+(cam.ortho?0:oy),dz=cam.f[2]+(cam.ortho?0:oz);
        if(Math.abs(dy)<1e-5)return null;
        const t=(planeY-cam.y-(cam.ortho?oy:0))/dy;
        if(!(t>0) || !Number.isFinite(t))return null;
        return {x:cam.x+(cam.ortho?ox:0)+dx*t,z:cam.z+(cam.ortho?oz:0)+dz*t};
    }
    const valueOr=(v,fallback)=>v==null?fallback:v;
    function loft(x,y,z,profile,color,yaw=0,pitch=0,roll=0){
        if (!Array.isArray(profile)||profile.length<2||profile.length>24) throw new RangeError("loft profile");
        let prev=-Infinity;
        const rows=profile.map(([z,rx,ry,ox=0,oy=0])=>{
            if(![z,rx,ry,ox,oy].every(v=>Number.isFinite(v)&&Math.abs(v)<=20000)||rx<=0||ry<=0||z<=prev)throw new RangeError("loft radii and Z");
            prev=z;
            return [z,rx,ry,ox,oy];
        });
        emit("loft",x,y,z,rows,color,yaw,pitch,roll);
    }

    // ---------- Audio bridge ----------
    function audioDispatch(op,a,b){
        if(native && host && host.audio) host.audio(op,a===undefined?null:a,b===undefined?null:b);
        else if(webHost && webHost.audio) webHost.audio.dispatch(op,a,b);
    }
    const audioApi=Object.freeze({
        volume:(bus,val)=>audioDispatch("volume",String(bus||"master"),Number(val)),
        mute:(bus,muted)=>audioDispatch("mute",String(bus||"master"),!!muted),
        stopAll:()=>audioDispatch("stopAll",null,null),
    });

    // ---------- Save / Load bridge ----------
    const memSaves=new Map();
    const validSlot=s=>typeof s==="string"&&/^[A-Za-z0-9_-]{1,32}$/.test(s);
    const saveApi=Object.freeze({
        set:(slot,data,version=1)=>{
            if(!validSlot(slot))return false;
            if(native && host && host.save) return !!host.save("set",slot,data,Math.max(1,version|0));
            if(webHost && webHost.save) return !!webHost.save.set(slot,data,Math.max(1,version|0));
            const raw=encode({version:Math.max(1,version|0),updated_at:Math.floor(Date.now()/1000),data});
            if(raw.length>262144||(!memSaves.has(slot)&&memSaves.size>=16))return false;
            memSaves.set(slot,raw);
            return true;
        },
        get:(slot,fallback=null)=>{
            if(!validSlot(slot))return fallback;
            if(native && host && host.save){
                const r=host.save("get",slot,null,0);
                return r===undefined||r===null?fallback:r;
            }
            if(webHost && webHost.save) return webHost.save.get(slot,fallback);
            const raw=memSaves.get(slot);
            if(!raw)return fallback;
            try{return decode(raw).data;}catch{return fallback;}
        },
        meta:(slot)=>{
            if(!validSlot(slot))return null;
            if(native && host && host.save) return host.save("meta",slot,null,0);
            if(webHost && webHost.save) return webHost.save.meta(slot);
            const raw=memSaves.get(slot);
            if(!raw)return null;
            try{const o=decode(raw);return {version:o.version,updatedAt:o.updated_at,bytes:raw.length};}catch{return null;}
        },
        del:(slot)=>{
            if(!validSlot(slot))return false;
            if(native && host && host.save) return !!host.save("del",slot,null,0);
            if(webHost && webHost.save) return !!webHost.save.del(slot);
            return memSaves.delete(slot);
        },
        keys:()=>{
            if(native && host && host.save) return host.save("keys","",null,0)||[];
            if(webHost && webHost.save) return webHost.save.keys();
            return Array.from(memSaves.keys()).sort();
        },
        clear:()=>{
            if(native && host && host.save) host.save("clear","",null,0);
            else if(webHost && webHost.save) webHost.save.clear();
            else memSaves.clear();
        },
    });

    // ---------- Animation State Machine, Tweens & Keyframe Tracks ----------
    const EASE=Object.freeze({
        linear:t=>t,
        inQuad:t=>t*t,
        outQuad:t=>t*(2-t),
        inOutQuad:t=>t<.5?2*t*t:-1+(4-2*t)*t,
        inCubic:t=>t*t*t,
        outCubic:t=>1-Math.pow(1-t,3),
        inOutCubic:t=>t<.5?4*t*t*t:1-Math.pow(-2*t+2,3)/2,
        inQuart:t=>t*t*t*t,
        outQuart:t=>1-Math.pow(1-t,4),
        inOutQuart:t=>t<.5?8*t*t*t*t:1-Math.pow(-2*t+2,4)/2,
        smoothstep:t=>t*t*(3-2*t),
        outBack:t=>{const c=1.70158,u=t-1;return 1+(c+1)*u*u*u+c*u*u;},
        outBounce:t=>t<1/2.75?7.5625*t*t:t<2/2.75?7.5625*(t-=1.5/2.75)*t+.75:t<2.5/2.75?7.5625*(t-=2.25/2.75)*t+.9375:7.5625*(t-=2.625/2.75)*t+.984375,
        outElastic:t=>t<=0?0:t>=1?1:Math.pow(2,-10*t)*Math.sin((t*10-.75)*(2*Math.PI/3))+1,
    });
    const easeFn=e=>typeof e==="function"?e:(EASE[e]||EASE.linear);
    function lerpVal(a,b,u){
        if(typeof a==="number"&&typeof b==="number")return a+(b-a)*u;
        if(Array.isArray(a)&&Array.isArray(b))return a.map((v,i)=>v+((b[i]??v)-v)*u);
        if(a&&b&&typeof a==="object"&&typeof b==="object"){
            const out={};
            for(const k of Object.keys(a))out[k]=typeof a[k]==="number"&&typeof b[k]==="number"?a[k]+(b[k]-a[k])*u:a[k];
            return out;
        }
        return u<.5?a:b;
    }
    const tweens=new Map();
    function stepTweens(dt){
        for(const [id,tw] of tweens){
            tw.t=Math.min(tw.dur,tw.t+dt);
            const u=tw.dur>0?tw.t/tw.dur:1;
            tw.val=lerpVal(tw.from,tw.to,tw.ease(u));
            if(tw.t>=tw.dur)tw.done=true;
        }
    }
    function sampleTrack(keys,t,loop=false){
        if(!Array.isArray(keys)||keys.length===0)return 0;
        if(keys.length===1)return keys[0].v;
        const first=keys[0].t, last=keys[keys.length-1].t, span=last-first;
        if(loop&&span>1e-6)t=first+(((t-first)%span)+span)%span;
        if(t<=first)return keys[0].v;
        if(t>=last)return keys[keys.length-1].v;
        for(let i=0;i<keys.length-1;i++){
            const a=keys[i], b=keys[i+1];
            if(t>=a.t&&t<=b.t){
                const u=(t-a.t)/Math.max(1e-6,b.t-a.t);
                return lerpVal(a.v,b.v,easeFn(b.ease||a.ease)(u));
            }
        }
        return keys[keys.length-1].v;
    }
    function createMachine(cfg={}){
        const states=cfg.states||{};
        const transitions=Array.isArray(cfg.transitions)?cfg.transitions:[];
        const params={...(cfg.params||{})};
        const triggers=new Set();
        let state=cfg.initial||Object.keys(states)[0]||"idle";
        let prev=null, time=0, prevTime=0, blendElapsed=0, blendDur=0;
        function go(next,blend=0){
            if(!states[next]||next===state)return false;
            prev=state;
            prevTime=time;
            state=next;
            time=0;
            blendDur=Math.max(0,Number(blend)||0);
            blendElapsed=0;
            return true;
        }
        function update(dt){
            const events=[];
            const cur=states[state]||{};
            const speed=Number(cur.speed??1);
            const dur=Math.max(1e-4,Number(cur.duration??1));
            const loop=cur.loop!==false;
            const prevT=time;
            time+=Math.max(0,dt)*speed;
            if(blendDur>0){
                blendElapsed=Math.min(blendDur,blendElapsed+Math.max(0,dt));
                if(blendElapsed>=blendDur){prev=null;blendDur=0;}
            }
            if(Array.isArray(cur.events)){
                const wrapped=loop&&time>=dur;
                const tNow=loop?time%dur:Math.min(time,dur);
                for(const ev of cur.events){
                    const at=Number(ev.at);
                    const fired=wrapped?(at>prevT&&at<=dur)||(at>=0&&at<=tNow):(at>prevT&&at<=tNow);
                    if(fired&&ev.name)events.push(ev.name);
                }
            }
            if(loop){
                if(time>=dur)time%=dur;
            }else if(time>=dur){
                time=dur;
                if(cur.next&&states[cur.next])go(cur.next,cur.nextBlend||0.12);
            }
            for(const tr of transitions){
                if(tr.from!=="*"&&tr.from!==state)continue;
                const ok=typeof tr.when==="function"
                    ? !!tr.when(params,{state,time,normalized:time/dur,trigger:n=>triggers.has(n)})
                    : tr.trigger?triggers.has(tr.trigger):false;
                if(ok&&go(tr.to,tr.blend||0))break;
            }
            triggers.clear();
            return events;
        }
        return {
            get state(){return state;},
            get prev(){return prev;},
            get time(){return time;},
            get normalized(){const d=Math.max(1e-4,Number((states[state]||{}).duration??1));return Math.min(1,time/d);},
            get blend(){return blendDur>0?Math.min(1,blendElapsed/blendDur):1;},
            get params(){return params;},
            set(k,v){params[k]=v;},
            trigger(name){triggers.add(String(name));},
            go,
            update,
            pose(){
                const cur=states[state]||{};
                return {clip:cur.clip!=null?cur.clip:state,time,loop:cur.loop!==false,blend:blendDur>0?blendElapsed/blendDur:1};
            },
        };
    }
    const animApi=Object.freeze({
        ease:EASE,
        track:sampleTrack,
        machine:createMachine,
        tween:(id,from,to,dur=0.25,ease="outCubic")=>{
            const key=String(id);
            tweens.set(key,{from,to,dur:Math.max(0,Number(dur)||0),t:0,val:from,ease:easeFn(ease),done:dur<=0});
            if(dur<=0)tweens.get(key).val=to;
            return tweens.get(key).val;
        },
        value:(id,fallback=0)=>{const tw=tweens.get(String(id));return tw?tw.val:fallback;},
        done:(id)=>{const tw=tweens.get(String(id));return !tw||tw.done;},
        step:stepTweens,
    });

    // ---------- 2D & 3D Rigid-Body Physics + Navigation bridges ----------
    const p2Call=(op,args={})=>native&&host&&host.phys2d?host.phys2d(op,args):webHost&&webHost.phys2d?webHost.phys2d(op,args):null;
    const p3Call=(op,args={})=>native&&host&&host.phys3d?host.phys3d(op,args):webHost&&webHost.phys3d?webHost.phys3d(op,args):null;
    const navCall=(op,args={})=>native&&host&&host.nav?host.nav(op,args):webHost&&webHost.nav?webHost.nav(op,args):null;
    const phys2dApi=Object.freeze({
        world:(cfg={})=>p2Call("world",cfg),
        body:(cfg={})=>p2Call("body",cfg),
        remove:(id)=>p2Call("remove",{id}),
        joint:(cfg={})=>p2Call("joint",cfg),
        step:(dt=1/60)=>p2Call("step",{dt}),
        get:(id)=>p2Call("get",{id}),
        list:()=>p2Call("list",{})||[],
        setPos:(id,x,y,angle)=>p2Call("setPos",angle===undefined?{id,x,y}:{id,x,y,angle}),
        setVel:(id,vx,vy,omega)=>p2Call("setVel",omega===undefined?{id,vx,vy}:{id,vx,vy,omega}),
        applyImpulse:(id,ix,iy)=>p2Call("applyImpulse",{id,ix,iy}),
        applyForce:(id,fx,fy)=>p2Call("applyForce",{id,fx,fy}),
        raycast:(x,y,dx,dy,maxDist=1000,mask=0xffffffff)=>p2Call("raycast",{x,y,dx,dy,maxDist,mask}),
        overlapCircle:(x,y,r,mask=0xffffffff)=>p2Call("overlapCircle",{x,y,r,mask})||[],
        moveAndSlide:(id,vx,vy,dt=1/60)=>p2Call("moveAndSlide",{id,vx,vy,dt}),
        contacts:(id)=>p2Call("contacts",id?{id}:{})||[],
        clear:()=>p2Call("clear",{}),
    });
    const phys3dApi=Object.freeze({
        world:(cfg={})=>p3Call("world",cfg),
        body:(cfg={})=>p3Call("body",cfg),
        remove:(id)=>p3Call("remove",{id}),
        joint:(cfg={})=>p3Call("joint",cfg),
        step:(dt=1/60)=>p3Call("step",{dt}),
        get:(id)=>p3Call("get",{id}),
        list:()=>p3Call("list",{})||[],
        setPos:(id,x,y,z)=>p3Call("setPos",{id,x,y,z}),
        setVel:(id,vx,vy,vz)=>p3Call("setVel",{id,vx,vy,vz}),
        applyImpulse:(id,ix,iy,iz)=>p3Call("applyImpulse",{id,ix,iy,iz}),
        applyForce:(id,fx,fy,fz)=>p3Call("applyForce",{id,fx,fy,fz}),
        moveAndSlide:(id,vx,vy,vz,dt=1/60)=>p3Call("moveAndSlide",{id,vx,vy,vz,dt}),
        raycast:(x,y,z,dx,dy,dz,maxDist=200,mask=0xffffffff)=>p3Call("raycast",{x,y,z,dx,dy,dz,maxDist,mask}),
        sweepSphere:(x,y,z,dx,dy,dz,r=0.5,maxDist=200,mask=0xffffffff)=>p3Call("sweepSphere",{x,y,z,dx,dy,dz,r,maxDist,mask}),
        contacts:(id)=>p3Call("contacts",id?{id}:{})||[],
        clear:()=>p3Call("clear",{}),
    });
    const navApi=Object.freeze({
        grid:(id,cols,rows,cell=32,ox=0,oy=0)=>navCall("grid",{id,cols,rows,cell,ox,oy}),
        setBlocked:(id,col,row,blocked=true)=>navCall("setBlocked",{id,col,row,blocked}),
        setCost:(id,col,row,cost=1)=>navCall("setCost",{id,col,row,cost}),
        findPath:(id,sx,sy,gx,gy,smooth=true)=>navCall("findPath",{id,sx,sy,gx,gy,smooth})||[],
        flowField:(grid,id,gx,gy)=>navCall("flowField",{grid,id,gx,gy}),
        sampleFlow:(id,x,y)=>navCall("sampleFlow",{id,x,y})||{x:0,y:0,dist:-1},
        mesh:(id,verts,polys)=>navCall("mesh",{id,verts,polys}),
        findPath3d:(id,sx,sy,sz,gx,gy,gz)=>navCall("findPath3d",{id,sx,sy,sz,gx,gy,gz})||[],
        crowdCreate:(id,cfg={})=>navCall("crowdCreate",{id,...cfg}),
        crowdAdd:(id,agent,x,y,r=8,maxSpeed=120)=>navCall("crowdAdd",{id,agent,x,y,r,maxSpeed}),
        crowdGoal:(id,agent,gx,gy)=>navCall("crowdGoal",{id,agent,gx,gy}),
        crowdBindFlow:(id,flowField,grid=null)=>navCall("crowdBindFlow",{id,flowField,grid}),
        crowdStep:(id,dt=1/60)=>navCall("crowdStep",{id,dt}),
        crowdAgents:(id)=>navCall("crowdAgents",{id})||[],
        clear:()=>navCall("clear",{}),
    });

    const netCall=(op,args={})=>native&&host&&host.net?host.net(op,args):webHost&&webHost.net?webHost.net(op,args):null;
    const netApi=Object.freeze({
        host:(cfg={})=>netCall("host",cfg),
        connect:(url,cfg={})=>netCall("connect",{url,...cfg}),
        status:()=>netCall("status",{})||{connected:false,id:null,isHost:false,peers:[]},
        sync:(data)=>!!netCall("sync",{data}),
        broadcast:(data)=>!!netCall("broadcast",{data}),
        send:(to,data)=>!!netCall("send",{to,data}),
        poll:()=>netCall("poll",{})||[],
        state:()=>netCall("state",{}),
        close:()=>!!netCall("close",{}),
    });
    const shaderApi=Object.freeze({
        define:(name,expr)=>{
            if(native&&host&&host.shader)return !!host.shader(String(name),String(expr));
            if(webHost&&webHost.shaders)return !!webHost.shaders.define(String(name),String(expr));
            return false;
        },
        defineCode:(name,code)=>{
            if(native&&host&&host.shaderCode)return !!host.shaderCode(String(name),String(code));
            if(webHost&&webHost.shaders&&webHost.shaders.defineCode)return !!webHost.shaders.defineCode(String(name),String(code));
            return false;
        },
        draw:(name,x,y,w,h,opts={})=>emit("shader",String(name).slice(0,32),x,y,w,h,opts||{}),
    });
    function lod(x,y,z,levels){
        if(!Array.isArray(levels)||!levels.length)return null;
        const d=cam?Math.hypot(x-cam.x,y-cam.y,z-cam.z):0;
        for(const lv of levels){
            if(lv&&(lv.maxDist==null||d<=lv.maxDist))return lv;
        }
        return levels[levels.length-1];
    }
    const xrApi=Object.freeze({
        stereo:(ipd=0.064)=>emit("xr",Math.max(0.01,Math.min(0.3,Number(ipd)||0.064))),
        off:()=>emit("xr",0),
    });

    const gfx=Object.freeze({
        width:W, height:H, has:role=>art.has(role), ray,
        camera,project,unprojectY,param,sweepCircle,loft,lod,
        sfx:(spec,opts)=>audioDispatch("sfx",spec,opts||{}),
        bgm:(spec,opts)=>audioDispatch("bgm",spec,opts||{}),
        bgmStop:(fade=0.25)=>audioDispatch("bgmStop",Number(fade),null),
        audio:audioApi,
        save:saveApi,
        anim:animApi,
        phys2d:phys2dApi,
        phys3d:phys3dApi,
        nav:navApi,
        net:netApi,
        shader:shaderApi,
        xr:xrApi,
        material:(opts=null)=>emit("material",opts&&typeof opts==="object"?opts:null),
        postfx:(name,opts={})=>emit("postfx",String(name||"").slice(0,24),opts||{}),
        swim:(role,x,y,z,size,yaw=0,pitch=0,roll=0,phase=0)=>emit("swim",role,x,y,z,size,yaw,pitch,roll,phase),
        ellipsoid:(x,y,z,rx,ry,rz,color,yaw=0,pitch=0,roll=0)=>emit("ellipsoid",x,y,z,rx,ry,rz,color,yaw,pitch,roll),
        ortho:(x,y,z,tx,ty,tz,height=12)=>camera(x,y,z,tx,ty,tz,60,Math.max(.01,Math.min(20000,height))),
        actor:(id,x,y,z,opt={})=>emit("actor",String(id),x,y,z,valueOr(opt.yaw,0),valueOr(opt.height,1.82),valueOr(opt.runSpeed,0),valueOr(opt.weapon,"none"),!!opt.fire,valueOr(opt.color,"#556777")),
        light:(x,y,z,ambient=.45,fog="#8898B3",distance=0)=>emit("light",x,y,z,ambient,fog,distance),
        box:(x,y,z,w,h,d,color,yaw=0,pitch=0,roll=0)=>emit("box",x,y,z,w,h,d,color,yaw,pitch,roll),
        sphere:(x,y,z,r,color)=>emit("sphere",x,y,z,r,color),
        cylinder:(x,y,z,r,h,color,yaw=0,pitch=0,roll=0)=>emit("cylinder",x,y,z,r,h,color,yaw,pitch,roll),
        cone:(x,y,z,r,h,color,yaw=0,pitch=0,roll=0)=>emit("cone",x,y,z,r,h,color,yaw,pitch,roll),
        ring3d:(x,y,z,r,h,color,yaw=0,pitch=0,roll=0)=>emit("ring3d",x,y,z,r,h,color,yaw,pitch,roll),
        model:(role,x,y,z,size,yaw=0,pitch=0,roll=0,anim=null)=>
            anim&&typeof anim==="object"
                ? emit("model",role,x,y,z,size,yaw,pitch,roll,valueOr(anim.clip,0),valueOr(anim.time,0),anim.loop!==false)
                : emit("model",role,x,y,z,size,yaw,pitch,roll),
        rect:native ? host.rect
                    : (x,y,w,h,color,r=0)=>emit("rect",x,y,w,h,color,r),
        strokeRect:(x,y,w,h,color,r=0,width=2)=>emit("strokeRect",x,y,w,h,color,r,width),
        gradient:(x,y,w,h,a,b,angle=90,r=0)=>emit("gradient",x,y,w,h,a,b,angle,r),
        glow:(x,y,r,color)=>emit("glow",x,y,r,color),
        panel:(x,y,w,h,accent="#B8ABFF",r=9)=>{
            emit("rect",x,y+3,w,h,"#0208185C",r);
            emit("gradient",x,y,w,h,"#111B2FEF","#08111FDF",92,r);
            emit("rect",x+r,y,w-2*r,1,accent+"60",0);
        },
        arc:(x,y,r,start,end,color,width=2)=>emit("arc",x,y,r,start,end,color,width),
        circle:(x,y,r,color)=>emit("circle",x,y,r,color),
        ring:(x,y,r,color,w=2)=>emit("ring",x,y,r,color,w),
        line:(x,y,u,v,color,w=2)=>emit("line",x,y,u,v,color,w),
        poly:(points,color)=>emit("poly",points.slice(0,128),color),
        text:(label,x,y,size=18,color="#ffffff",align="left",weight=620)=>emit("text",String(label).slice(0,96),x,y,size,color,align,weight),
        sprite:(role,x,y,w,h=w,angle=0,mirror=false)=>emit("sprite",String(role).slice(0,40),x,y,w,h,angle,!!mirror),
        finish:native
            ? (won,message)=>host.finish(!!won,String(message).slice(0,50))
            : (won,message)=>{if(!done)done=[!!won,String(message).slice(0,50)];}
    });
    const step=(() => {
        __NOVA_PROGRAM__
        return frame;
    })();
    if (native) {
        const empty = Object.freeze({});
        const defaultPose = Object.freeze({ yaw: 0, pitch: 0, roll: 0, available: false });
        const input = { down: empty, hit: empty, mx: 0, my: 0, dx: 0, dy: 0, fire: false, click: false, touch: false, pose: defaultPose };
        return function(dt, mx, my, dx, dy, fire, click, down, hit) {
            stepTweens(dt);
            input.mx = mx;
            input.my = my;
            input.dx = dx;
            input.dy = dy;
            input.fire = fire;
            input.click = click;
            input.down = down || empty;
            input.hit = hit || empty;
            input.touch = false;
            step(dt, input, gfx);
        };
    }
    const tick = function(dt, keys, observe) {
        stepTweens(dt);
        output.length=0;
        calls=0;
        const input=decode(keys);
        input.touch=!!input.touch;
        if(!input.pose)input.pose={yaw:0,pitch:0,roll:0,available:false};
        step(dt,observe ? observe(input) : input,gfx);
        return encode([output,done]);
    };
    tick.touch = step.touch;
    return tick;
})()