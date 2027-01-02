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
        effect:(bus,cfg)=>audioDispatch("effect",String(bus||"master"),cfg&&typeof cfg==="object"?cfg:null),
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
        setAngVel:(id,ax,ay,az)=>p3Call("setAngVel",{id,ax,ay,az}),
        applyImpulse:(id,ix,iy,iz)=>p3Call("applyImpulse",{id,ix,iy,iz}),
        applyForce:(id,fx,fy,fz)=>p3Call("applyForce",{id,fx,fy,fz}),
        applyTorque:(id,tx,ty,tz)=>p3Call("applyTorque",{id,tx,ty,tz}),
        wake:(id)=>p3Call("wake",id?{id}:{}),
        sleepStats:()=>p3Call("sleepStats",{})||{awake:0,sleeping:0,total:0},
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
    // Built-in deterministic rollback netcode (snapshot ring + input prediction + misprediction rewind/resim).
    let rb=null;
    function rbClone(v){return v===undefined?null:decode(encode(v));}
    const rollbackApi=Object.freeze({
        init:(cfg={})=>{
            const players=Math.max(2,Math.min(8,(cfg.players|0)||2));
            const maxRollback=Math.max(1,Math.min(30,(cfg.maxRollback|0)||8));
            const inputDelay=Math.max(0,Math.min(8,(cfg.inputDelay|0)||0));
            const localSlot=Math.max(0,Math.min(players-1,cfg.localSlot|0));
            rb={
                players,maxRollback,inputDelay,localSlot,
                frame:0,confirmedFrame:-1,rollbacks:0,lastRollbackDepth:0,
                snaps:new Map(),
                confirmed:Array.from({length:players},()=>new Map()),
                used:Array.from({length:players},()=>new Map()),
                lastConfirmed:Array.from({length:players},()=>null),
                dirtyFrom:Infinity,
            };
            return true;
        },
        feedRemote:(slot,frameNum,inputVal)=>{
            if(!rb)return false;
            const s=slot|0, f=frameNum|0;
            if(s<0||s>=rb.players||s===rb.localSlot||f<0)return false;
            const val=rbClone(inputVal);
            rb.confirmed[s].set(f,val);
            rb.lastConfirmed[s]=val;
            if(f<rb.frame){
                const prev=rb.used[s].get(f);
                if(encode(prev)!==encode(val)&&f<rb.dirtyFrom)rb.dirtyFrom=f;
            }
            return true;
        },
        step:(localInput,cbs={})=>{
            if(!rb)rollbackApi.init({});
            const f=rb.frame;
            const targetFrame=f+rb.inputDelay;
            const loc=rbClone(localInput);
            rb.confirmed[rb.localSlot].set(targetFrame,loc);
            rb.lastConfirmed[rb.localSlot]=loc;
            netCall("broadcast",{data:{__rb:1,slot:rb.localSlot,frame:targetFrame,input:loc}});
            // Ingest any pending network rollback frames
            const incoming=netCall("poll",{})||[];
            for(const ev of incoming){
                const d=ev&&ev.data;
                if(d&&d.__rb===1)rollbackApi.feedRemote(d.slot,d.frame,d.input);
            }
            // Rewind & resimulate if a late remote input invalidated our prediction
            const minSnap=Math.max(0,f-rb.maxRollback);
            if(rb.dirtyFrom<f&&typeof cbs.load==="function"&&typeof cbs.advance==="function"){
                const start=Math.max(minSnap,rb.dirtyFrom);
                const snap=rb.snaps.get(start);
                if(snap!==undefined){
                    cbs.load(rbClone(snap));
                    rb.rollbacks++;
                    rb.lastRollbackDepth=f-start;
                    for(let k=start;k<f;k++){
                        if(typeof cbs.save==="function")rb.snaps.set(k,rbClone(cbs.save()));
                        const frameInputs=new Array(rb.players);
                        for(let p=0;p<rb.players;p++){
                            const inp=rb.confirmed[p].has(k)?rb.confirmed[p].get(k):rb.lastConfirmed[p];
                            rb.used[p].set(k,rbClone(inp));
                            frameInputs[p]=rbClone(inp);
                        }
                        cbs.advance(frameInputs,k);
                    }
                }
                rb.dirtyFrom=Infinity;
            }
            // Snapshot current frame before advancing
            if(typeof cbs.save==="function")rb.snaps.set(f,rbClone(cbs.save()));
            const frameInputs=new Array(rb.players);
            let allConfirmed=true;
            for(let p=0;p<rb.players;p++){
                const has=rb.confirmed[p].has(f);
                if(!has)allConfirmed=false;
                const inp=has?rb.confirmed[p].get(f):rb.lastConfirmed[p];
                rb.used[p].set(f,rbClone(inp));
                frameInputs[p]=rbClone(inp);
            }
            if(typeof cbs.advance==="function")cbs.advance(frameInputs,f);
            if(allConfirmed&&f>rb.confirmedFrame)rb.confirmedFrame=f;
            rb.frame=f+1;
            const prune=rb.frame-rb.maxRollback-4;
            if(prune>=0){
                rb.snaps.delete(prune);
                for(let p=0;p<rb.players;p++){rb.confirmed[p].delete(prune);rb.used[p].delete(prune);}
            }
            return {frame:rb.frame,confirmedFrame:rb.confirmedFrame,rollbacks:rb.rollbacks,lastRollbackDepth:rb.lastRollbackDepth,predicted:!allConfirmed};
        },
        stats:()=>rb?{frame:rb.frame,confirmedFrame:rb.confirmedFrame,rollbacks:rb.rollbacks,lastRollbackDepth:rb.lastRollbackDepth}:null,
        reset:()=>{rb=null;return true;},
    });
    const netApi=Object.freeze({
        host:(cfg={})=>netCall("host",cfg),
        connect:(url,cfg={})=>netCall("connect",{url,...cfg}),
        ping:()=>!!netCall("ping",{}),
        status:()=>netCall("status",{})||{connected:false,id:null,room:null,isHost:false,peers:[],rttMs:0,jitterMs:0},
        sync:(data)=>!!netCall("sync",{data}),
        broadcast:(data)=>!!netCall("broadcast",{data}),
        send:(to,data)=>!!netCall("send",{to,data}),
        poll:()=>netCall("poll",{})||[],
        state:()=>netCall("state",{}),
        close:()=>!!netCall("close",{}),
        rollback:rollbackApi,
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
    const xrCall=(op,args={})=>native&&host&&host.xr?host.xr(op,args):webHost&&webHost.xr?webHost.xr(op,args):null;
    const defaultXr=Object.freeze({active:false,mode:"off",head:{x:0,y:1.65,z:0,yaw:0,pitch:0,roll:0},hands:[]});
    let xrActiveFlag=false;
    const xrApi=Object.freeze({
        stereo:(ipd=0.064)=>emit("xr",Math.max(0.01,Math.min(0.3,Number(ipd)||0.064))),
        off:()=>{xrActiveFlag=false;xrCall("exit",{});emit("xr",0);},
        enter:(ipd=0.064)=>{xrActiveFlag=true;const v=Math.max(0.01,Math.min(0.3,Number(ipd)||0.064));emit("xr",v);return xrCall("enter",{ipd:v})||{active:true,mode:"stereo",ipd:v};},
        exit:()=>{xrActiveFlag=false;emit("xr",0);return xrCall("exit",{})||{active:false,mode:"off"};},
        info:()=>xrCall("info",{})||{openxrAvailable:false,webxrAvailable:false,runtime:"stereo-fallback",active:false,mode:"off",ipd:0.064},
    });

    // ---------- Remappable Actions + Gamepad Rumble ----------
    const actionBinds=new Map([
        ["up",["w","up","pad:up","pad:ly-"]],
        ["down",["s","down","pad:down","pad:ly+"]],
        ["left",["a","left","pad:left","pad:lx-"]],
        ["right",["d","right","pad:right","pad:lx+"]],
        ["jump",["space","pad:a"]],
        ["fire",["mouse:left","j","pad:rt","pad:x"]],
        ["dash",["shift","k","pad:b","pad:rb"]],
        ["confirm",["enter","space","pad:a"]],
        ["cancel",["escape","pad:b"]],
    ]);
    let curInput=null;
    function readBinding(inp,spec,edge){
        if(!inp||typeof spec!=="string")return 0;
        if(spec==="mouse:left")return edge?(inp.click?1:0):(inp.fire?1:0);
        if(spec.startsWith("pad:")){
            const tok=spec.slice(4);
            const pads=Array.isArray(inp.pads)?inp.pads:[];
            for(const p of pads){
                if(!p||!p.connected)continue;
                if(!edge){
                    if(tok==="lx+")return Math.max(0,(p.axes&&p.axes[0])||0);
                    if(tok==="lx-")return Math.max(0,-((p.axes&&p.axes[0])||0));
                    if(tok==="ly+")return Math.max(0,(p.axes&&p.axes[1])||0);
                    if(tok==="ly-")return Math.max(0,-((p.axes&&p.axes[1])||0));
                    if(tok==="rx+")return Math.max(0,(p.axes&&p.axes[2])||0);
                    if(tok==="rx-")return Math.max(0,-((p.axes&&p.axes[2])||0));
                    if(tok==="ry+")return Math.max(0,(p.axes&&p.axes[3])||0);
                    if(tok==="ry-")return Math.max(0,-((p.axes&&p.axes[3])||0));
                    if(tok==="lt")return (p.axes&&p.axes[4])||0;
                    if(tok==="rt")return (p.axes&&p.axes[5])||0;
                }
                const map=edge?p.hit:p.down;
                if(map&&map[tok])return 1;
            }
            return 0;
        }
        const map=edge?inp.hit:inp.down;
        return map&&map[spec]?1:0;
    }
    function actionVal(inp,name,edge){
        const list=actionBinds.get(String(name));
        if(!list)return 0;
        let best=0;
        for(const s of list){
            const v=readBinding(inp,s,edge);
            if(v>best)best=v;
        }
        return best;
    }
    function attachInputHelpers(inp){
        curInput=inp;
        if(!Array.isArray(inp.pads))inp.pads=[];
        if(!inp.xr)inp.xr=xrCall("pose",{})||defaultXr;
        inp.action=(name)=>actionVal(inp,name,false)>0.35;
        inp.actionValue=(name)=>actionVal(inp,name,false);
        inp.actionHit=(name)=>actionVal(inp,name,true)>0.35;
        inp.axis=(neg,pos)=>Math.max(-1,Math.min(1,actionVal(inp,pos,false)-actionVal(inp,neg,false)));
        return inp;
    }
    const inputApi=Object.freeze({
        bind:(name,keys)=>{
            if(typeof name!=="string"||!name)return false;
            const list=Array.isArray(keys)?keys.map(String):[String(keys)];
            actionBinds.set(name,list.slice(0,12));
            return true;
        },
        unbind:(name)=>actionBinds.delete(String(name)),
        bindings:()=>{const o={};for(const [k,v] of actionBinds)o[k]=v.slice();return o;},
        rumble:(pad=0,low=0.5,high=0.5,durMs=140)=>{
            if(native&&host&&host.rumble)return !!host.rumble(pad|0,Number(low)||0,Number(high)||0,Math.max(10,durMs|0));
            if(webHost&&webHost.rumble)return !!webHost.rumble(pad|0,Number(low)||0,Number(high)||0,Math.max(10,durMs|0));
            return false;
        },
    });

    // ---------- Live Frame Profiler (`g.prof`) ----------
    const webProfScopes=new Map(), webProfTimes={}, webProfHist=[];
    let webProfOverlay=false;
    const profApi=Object.freeze({
        begin:(label)=>{
            const k=String(label||"").slice(0,24);
            if(native&&host&&host.prof)return host.prof("begin",k);
            webProfScopes.set(k,Date.now());
            return true;
        },
        end:(label)=>{
            const k=String(label||"").slice(0,24);
            if(native&&host&&host.prof)return host.prof("end",k);
            const t0=webProfScopes.get(k);
            if(t0!=null){webProfScopes.delete(k);webProfTimes[k]=(webProfTimes[k]||0)+(Date.now()-t0);}
            return true;
        },
        overlay:(on)=>{
            if(native&&host&&host.prof)return !!host.prof("overlay",on===undefined?null:!!on);
            webProfOverlay=on===undefined?!webProfOverlay:!!on;
            return webProfOverlay;
        },
        stats:()=>{
            if(native&&host&&host.prof)return host.prof("stats");
            if(webHost&&webHost.prof)return webHost.prof.stats(webProfTimes,webProfOverlay);
            const avg=webProfHist.length?webProfHist.reduce((a,b)=>a+b,0)/webProfHist.length:16.67;
            return {fps:1000/Math.max(0.1,avg),ms:avg,p95:avg,low1:1000/Math.max(0.1,avg),drawCalls:calls,scriptMs:0,overlay:webProfOverlay,scopes:{...webProfTimes}};
        },
    });

    // ---------- Declarative Responsive Player UI Layout (`g.ui`) ----------
    const UI_THEMES={
        dark:{bg:"#0F172AE0",panel:"#17233BE6",border:"#64748B55",text:"#F8FAFC",muted:"#94A3B8",accent:"#38BDF8",btn:"#1E293B",btnHover:"#334155",btnFocus:"#0284C7",barBg:"#0B1120"},
        glass:{bg:"#141F36B8",panel:"#1E2E4E9C",border:"#E2E8F048",text:"#F8FAFC",muted:"#CBD5E1",accent:"#60A5FA",btn:"#1E293BB0",btnHover:"#334155C8",btnFocus:"#3B82F6CC",barBg:"#0F172AA0",blur:true},
        light:{bg:"#F8FAFCF0",panel:"#FFFFFFF5",border:"#CBD5E1B0",text:"#0F172A",muted:"#475569",accent:"#2563EB",btn:"#E2E8F0",btnHover:"#CBD5E1",btnFocus:"#3B82F6",barBg:"#E2E8F0"},
        retro:{bg:"#090A14F0",panel:"#131628F0",border:"#4ADE80A0",text:"#DCFCE7",muted:"#86EFAC",accent:"#22C55E",btn:"#14532D",btnHover:"#166534",btnFocus:"#22C55E",barBg:"#052E16"},
    };
    const uiStack=[];
    let uiFocusList=[], uiFocusIdx=0, uiPrevFocusCount=0;
    const uiTheme=()=>UI_THEMES[(uiStack[0]&&uiStack[0].theme)||"dark"]||UI_THEMES.dark;
    function uiAlloc(w,h){
        const top=uiStack[uiStack.length-1];
        if(!top)return {x:24,y:24,w:w||200,h:h||36};
        const bw=w||Math.max(40,top.dir==="row"?(top.w-top.pad*2)/Math.max(1,top.cols||2):top.w-top.pad*2);
        const bh=h||36;
        const rx=top.cx, ry=top.cy;
        if(top.dir==="row"){top.cx+=bw+top.gap;top.maxH=Math.max(top.maxH,bh);}
        else {top.cy+=bh+top.gap;top.maxW=Math.max(top.maxW,bw);}
        return {x:rx,y:ry,w:bw,h:bh};
    }
    // ---------- Shared Visual 2D/3D Level Editor (`g.level`, F2 canvas edit) ----------
    const lvCall=(op,args={})=>native&&host&&host.level?host.level(op,args):webHost&&webHost.level?webHost.level(op,args):null;
    const levelApi=Object.freeze({
        doc:()=>lvCall("doc",{})||{version:1,gridSnap:0,editMode:false,selected:null,entities:[]},
        entities:()=>lvCall("entities",{})||[],
        get:(id)=>lvCall("get",{id}),
        add:(spec)=>lvCall("add",spec||{}),
        set:(id,patch)=>lvCall("set",{...(patch||{}),id}),
        duplicate:(id,dx=24,dy=0,dz=0)=>lvCall("duplicate",{id,dx,dy,dz}),
        remove:(id)=>!!lvCall("remove",{id}),
        undo:()=>!!lvCall("undo",{}),
        redo:()=>!!lvCall("redo",{}),
        snap:(grid)=>lvCall("snap",grid===undefined?{}:{grid}),
        select:(id)=>lvCall("select",{id}),
        editMode:(on)=>!!lvCall("editMode",on===undefined?{}:{enabled:!!on}),
        worldPos:(id)=>lvCall("worldPos",{id}),
        gizmo:(mode)=>lvCall("gizmo",mode===undefined?{}:{mode:String(mode)}),
        prefabSave:(name,id)=>!!lvCall("prefabSave",{name:String(name||""),id:String(id||"")}),
        prefabSpawn:(name,x=0,y=0,z=0)=>lvCall("prefabSpawn",{name:String(name||""),x,y,z})||[],
        draw:()=>{
            const d=levelApi.doc();
            const inp=curInput;
            if(d.editMode&&inp){
                if(inp.click){
                    const hitId=lvCall("pick2d",{x:inp.mx,y:inp.my});
                    lvCall("select",{id:hitId});
                    d.selected=hitId;
                }else if(inp.fire&&d.selected&&(inp.dx||inp.dy)){
                    lvCall("set",{id:d.selected,dx:inp.dx,dy:inp.dy});
                }
                if(inp.hit.g)lvCall("snap",{grid:d.gridSnap>0?0:16});
                if(inp.hit.z)lvCall("undo",{});
                if(inp.hit.y)lvCall("redo",{});
                if(inp.hit.d&&d.selected)lvCall("duplicate",{id:d.selected,dx:24,dy:24,dz:0});
            }
            const ents=lvCall("entities",{})||[];
            for(const e of ents){
                const sel=d.editMode&&d.selected===e.id;
                if(e.kind==="rect"){
                    emit("rect",e.x,e.y,e.sx,e.sy,e.color||"#7cc4ff",0);
                    if(sel)emit("strokeRect",e.x-2,e.y-2,e.sx+4,e.sy+4,"#38bdf8",2,2.5);
                }else if(e.kind==="circle"){
                    emit("circle",e.x,e.y,e.sx,e.color||"#7cc4ff");
                    if(sel)emit("ring",e.x,e.y,e.sx+4,"#38bdf8",2.5);
                }else if(e.kind==="sprite"&&e.role){
                    emit("sprite",e.role,e.x,e.y,e.sx,e.sy,e.rz||0,false);
                    if(sel)emit("strokeRect",e.x-e.sx*0.5-2,e.y-e.sy*0.5-2,e.sx+4,e.sy+4,"#38bdf8",2,2.5);
                }else if(e.kind==="sphere"){
                    emit("sphere",e.x,e.y,e.z,e.sx,sel?"#38bdf8":(e.color||"#7cc4ff"));
                }else if(e.kind==="cylinder"){
                    emit("cylinder",e.x,e.y,e.z,e.sx,e.sy,sel?"#38bdf8":(e.color||"#7cc4ff"),e.ry||0,e.rx||0,e.rz||0);
                }else if(e.kind==="cone"){
                    emit("cone",e.x,e.y,e.z,e.sx,e.sy,sel?"#38bdf8":(e.color||"#7cc4ff"),e.ry||0,e.rx||0,e.rz||0);
                }else if(e.kind==="model"&&e.role){
                    emit("model",e.role,e.x,e.y,e.z,e.sx,e.ry||0,e.rx||0,e.rz||0);
                }else{
                    emit("box",e.x,e.y,e.z,e.sx,e.sy,e.sz,sel?"#38bdf8":(e.color||"#7cc4ff"),e.ry||0,e.rx||0,e.rz||0);
                }
            }
            if(d.editMode){
                emit("rect",12,H-42,420,30,"#0f172ae0",6);
                emit("text",`EDIT [F2] · Snap:${d.gridSnap||"Off"} [G] · Sel:${d.selected||"-"} · [D]Dup [Z]Undo`,22,H-27,13,"#38bdf8","left",620);
            }
            return ents.length;
        },
    });
    const uiApi=Object.freeze({
        begin:(opts={})=>{
            uiStack.length=0;
            const x=Math.max(8,Number(opts.x??24)), y=Math.max(8,Number(opts.y??24));
            const w=Math.min(W-x-8,Number(opts.w??320)), h=Math.min(H-y-8,Number(opts.h??240));
            const pad=Number(opts.pad??14), gap=Number(opts.gap??10);
            const theme=String(opts.theme||"dark");
            const th=UI_THEMES[theme]||UI_THEMES.dark;
            if(uiPrevFocusCount>0&&curInput){
                if(curInput.hit.tab||curInput.actionHit("down")||curInput.actionHit("right"))uiFocusIdx=(uiFocusIdx+1)%uiPrevFocusCount;
                else if(curInput.actionHit("up")||curInput.actionHit("left"))uiFocusIdx=(uiFocusIdx-1+uiPrevFocusCount)%uiPrevFocusCount;
            }
            uiFocusList=[];
            if(opts.backdrop!==false){
                if(th.blur)emit("postfx","backdropBlur",{x,y,w,h,radius:opts.radius??12,sigma:10,tint:th.bg});
                else emit("rect",x,y,w,h,th.bg,opts.radius??12);
                emit("strokeRect",x,y,w,h,th.border,opts.radius??12,1.5);
            }
            uiStack.push({x,y,w,h,pad,gap,dir:opts.dir==="row"?"row":"col",cx:x+pad,cy:y+pad,maxW:0,maxH:0,theme,cols:opts.cols||2});
        },
        row:(opts,fn)=>{
            if(typeof opts==="function"){fn=opts;opts={};}
            const o=opts||{};
            const box=uiAlloc(o.w,o.h||40);
            const parent=uiStack[uiStack.length-1];
            uiStack.push({x:box.x,y:box.y,w:box.w,h:box.h,pad:Number(o.pad??0),gap:Number(o.gap??8),dir:"row",cx:box.x+Number(o.pad??0),cy:box.y+Number(o.pad??0),maxW:0,maxH:box.h,theme:parent?parent.theme:"dark",cols:o.cols||2});
            if(typeof fn==="function")fn();
            uiStack.pop();
        },
        col:(opts,fn)=>{
            if(typeof opts==="function"){fn=opts;opts={};}
            const o=opts||{};
            const box=uiAlloc(o.w,o.h||120);
            const parent=uiStack[uiStack.length-1];
            uiStack.push({x:box.x,y:box.y,w:box.w,h:box.h,pad:Number(o.pad??0),gap:Number(o.gap??8),dir:"col",cx:box.x+Number(o.pad??0),cy:box.y+Number(o.pad??0),maxW:box.w,maxH:0,theme:parent?parent.theme:"dark",cols:1});
            if(typeof fn==="function")fn();
            uiStack.pop();
        },
        label:(txt,opts={})=>{
            const th=uiTheme(), size=Number(opts.size??16), box=uiAlloc(opts.w,opts.h??(size+8));
            const align=opts.align||"left";
            const tx=align==="center"?box.x+box.w*0.5:align==="right"?box.x+box.w:box.x;
            emit("text",String(txt).slice(0,96),tx,box.y+box.h*0.5,size,opts.color||(opts.muted?th.muted:th.text),align,opts.weight??600);
            return box;
        },
        bar:(val,max=100,opts={})=>{
            const th=uiTheme(), box=uiAlloc(opts.w,opts.h??18), r=opts.radius??6;
            const ratio=Math.max(0,Math.min(1,max>0?Number(val)/Number(max):0));
            emit("rect",box.x,box.y,box.w,box.h,th.barBg,r);
            if(ratio>0.005)emit("rect",box.x,box.y,Math.max(r*2,box.w*ratio),box.h,opts.color||th.accent,r);
            emit("strokeRect",box.x,box.y,box.w,box.h,th.border,r,1);
            if(opts.label)emit("text",String(opts.label).slice(0,48),box.x+box.w*0.5,box.y+box.h*0.5,Math.max(11,box.h*0.65),th.text,"center",650);
            return box;
        },
        button:(id,txt,opts={})=>{
            const th=uiTheme(), box=uiAlloc(opts.w,opts.h??38), r=opts.radius??8;
            const idx=uiFocusList.length;
            uiFocusList.push(String(id));
            const inp=curInput;
            const hovered=!!(inp&&inp.mx>=box.x&&inp.mx<=box.x+box.w&&inp.my>=box.y&&inp.my<=box.y+box.h);
            if(hovered&&inp.click)uiFocusIdx=idx;
            const focused=idx===uiFocusIdx;
            const bg=hovered?th.btnHover:focused?th.btnFocus:th.btn;
            emit("rect",box.x,box.y,box.w,box.h,opts.color||bg,r);
            emit("strokeRect",box.x,box.y,box.w,box.h,focused?th.accent:th.border,r,focused?2:1);
            emit("text",String(txt).slice(0,64),box.x+box.w*0.5,box.y+box.h*0.5,Number(opts.size??16),th.text,"center",650);
            return !!((hovered&&inp&&inp.click)||(focused&&inp&&inp.actionHit("confirm")));
        },
        slider:(id,txt,value,min=0,max=100,step=1,opts={})=>{
            const th=uiTheme(), box=uiAlloc(opts.w,opts.h??42);
            const idx=uiFocusList.length;
            uiFocusList.push(String(id));
            const inp=curInput;
            let v=Number(value);
            const trackY=box.y+24, trackH=10;
            const hovered=!!(inp&&inp.mx>=box.x&&inp.mx<=box.x+box.w&&inp.my>=box.y&&inp.my<=box.y+box.h);
            if(hovered&&inp.fire){
                uiFocusIdx=idx;
                const u=Math.max(0,Math.min(1,(inp.mx-box.x)/Math.max(1,box.w)));
                v=min+u*(max-min);
            }
            const focused=idx===uiFocusIdx;
            if(focused&&inp){
                if(inp.actionHit("right"))v+=step;
                else if(inp.actionHit("left"))v-=step;
            }
            if(step>0)v=min+Math.round((v-min)/step)*step;
            v=Math.max(min,Math.min(max,v));
            const ratio=max>min?(v-min)/(max-min):0;
            emit("text",`${txt}: ${Number(v.toFixed(2))}`.slice(0,64),box.x,box.y+10,13,focused?th.accent:th.text,"left",600);
            emit("rect",box.x,trackY,box.w,trackH,th.barBg,5);
            emit("rect",box.x,trackY,Math.max(10,box.w*ratio),trackH,th.accent,5);
            emit("circle",box.x+box.w*ratio,trackY+trackH*0.5,7,th.text);
            return v;
        },
        end:()=>{
            uiPrevFocusCount=uiFocusList.length;
            if(uiPrevFocusCount>0)uiFocusIdx%=uiPrevFocusCount;
            uiStack.length=0;
        },
    });

    const webParticles=new Map();
    const pCall=(op,args={})=>native&&host&&host.particles?host.particles(op,args):null;
    const particlesApi=Object.freeze({
        create:(id,cfg={})=>{
            const key=String(id||"p0");
            if(native&&host&&host.particles)return pCall("create",{...cfg,id:key});
            const is3d=String(cfg.mode||"").toLowerCase()==="3d"||!!cfg.is3d;
            const em={is3d,max:Math.max(1,Math.min(4096,Number(cfg.max)||(is3d?256:1024))),x:+cfg.x||0,y:+cfg.y||0,z:+cfg.z||0,gx:+cfg.gx||0,gy:cfg.gy==null?(is3d?-9.8:240):+cfg.gy,gz:+cfg.gz||0,drag:Math.max(0,+cfg.drag||0.05),speed:Math.max(0,cfg.speed==null?(is3d?6:180):+cfg.speed),speedVar:Math.max(0,cfg.speedVar==null?(is3d?2:60):+cfg.speedVar),angle:cfg.angle==null?-Math.PI/2:+cfg.angle,spread:cfg.spread==null?Math.PI*2:+cfg.spread,life:Math.max(0.05,+cfg.life||0.9),lifeVar:Math.max(0,+cfg.lifeVar||0.25),size:Math.max(0.02,cfg.size==null?(is3d?0.25:8):+cfg.size),sizeEnd:Math.max(0,cfg.sizeEnd==null?(is3d?0.05:2):+cfg.sizeEnd),color:String(cfg.color||"#ffcc55"),shape:String(cfg.shape||"circle").toLowerCase(),rate:Math.max(0,+cfg.rate||0),acc:0,list:[]};
            webParticles.set(key,em);
            if(cfg.burst>0)particlesApi.emit(key,cfg.burst);
            return key;
        },
        emit:(id,count=16,opts={})=>{
            const key=String(id||"p0");
            if(native&&host&&host.particles)return pCall("emit",{...opts,id:key,count});
            const em=webParticles.get(key);if(!em)return 0;
            const n=Math.min(Math.max(0,count|0),em.max-em.list.length);
            const ox=opts.x!=null?+opts.x:em.x,oy=opts.y!=null?+opts.y:em.y,oz=opts.z!=null?+opts.z:em.z;
            for(let k=0;k<n;k++){
                const spd=Math.max(0,(opts.speed!=null?+opts.speed:em.speed)+(Math.random()*2-1)*em.speedVar);
                const lf=Math.max(0.05,em.life+(Math.random()*2-1)*em.lifeVar);
                let vx=0,vy=0,vz=0;
                if(em.is3d){const th=Math.random()*Math.PI*2,cp=1-Math.random()*(1-Math.cos(em.spread*0.5)||0.01),sp=Math.sqrt(Math.max(0,1-cp*cp));vx=sp*Math.cos(th)*spd;vy=cp*spd;vz=sp*Math.sin(th)*spd;}
                else{const a=(opts.angle!=null?+opts.angle:em.angle)+(Math.random()-0.5)*em.spread;vx=Math.cos(a)*spd;vy=Math.sin(a)*spd;}
                em.list.push({x:ox,y:oy,z:oz,vx,vy,vz,age:0,life:lf,s0:opts.size!=null?+opts.size:em.size,s1:em.sizeEnd});
            }
            return n;
        },
        setPos:(id,x,y,z=0)=>{
            const key=String(id||"p0");
            if(native&&host&&host.particles)return pCall("setPos",{id:key,x,y,z});
            const em=webParticles.get(key);if(!em)return false;em.x=+x||0;em.y=+y||0;em.z=+z||0;return true;
        },
        step:(dt=1/60,id="")=>{
            if(native&&host&&host.particles)return pCall("step",{dt,id:String(id||"")});
            const h=Math.max(1e-4,Math.min(0.05,+dt||1/60));let total=0;
            for(const [k,em] of webParticles){
                if(id&&k!==id)continue;
                const dm=Math.max(0,1-em.drag*h);
                for(let j=em.list.length-1;j>=0;j--){
                    const p=em.list[j];p.age+=h;if(p.age>=p.life){em.list.splice(j,1);continue;}
                    p.vx=(p.vx+em.gx*h)*dm;p.vy=(p.vy+em.gy*h)*dm;p.vz=(p.vz+em.gz*h)*dm;
                    p.x+=p.vx*h;p.y+=p.vy*h;p.z+=p.vz*h;
                }
                if(em.rate>0){em.acc+=em.rate*h;const c=Math.floor(em.acc);em.acc-=c;if(c>0)particlesApi.emit(k,c);}
                total+=em.list.length;
            }
            return total;
        },
        draw:(id)=>{
            const key=String(id||"p0");
            if(native&&host&&host.particlesDraw)return host.particlesDraw(key);
            const em=webParticles.get(key);if(!em)return 0;
            const lim=Math.min(em.list.length,em.is3d?256:1024);
            for(let j=0;j<lim;j++){
                const p=em.list[j],t=Math.min(1,p.age/p.life),sz=Math.max(0.02,p.s0+(p.s1-p.s0)*t);
                if(em.is3d){if(em.shape==="box")emit("box",p.x,p.y,p.z,sz,sz,sz,em.color,0,0,0);else emit("sphere",p.x,p.y,p.z,sz*0.5,em.color);}
                else{if(em.shape==="rect")emit("rect",p.x-sz*0.5,p.y-sz*0.5,sz,sz,em.color,0);else emit("circle",p.x,p.y,sz*0.5,em.color);}
            }
            return lim;
        },
        clear:(id="")=>{
            if(native&&host&&host.particles)return pCall("clear",{id:String(id||"")});
            if(!id)webParticles.clear();else{const em=webParticles.get(String(id));if(em)em.list.length=0;}
            return true;
        },
        stats:(id="")=>{
            if(native&&host&&host.particles)return pCall("stats",{id:String(id||"")})||{alive:0,emitters:0};
            let alive=0;if(id){const em=webParticles.get(String(id));alive=em?em.list.length:0;}else for(const em of webParticles.values())alive+=em.list.length;
            return {alive,emitters:webParticles.size};
        },
    });

    // ---------- Built-in 2D TileMap (`g.tilemap`) ----------
    const tilemaps=new Map();
    const tilemapApi=Object.freeze({
        create:(id,cols,rows,tileW=32,tileH=tileW,palette=null,ox=0,oy=0)=>{
            const key=String(id||"map0");
            const c=Math.max(1,Math.min(512,cols|0)), r=Math.max(1,Math.min(512,rows|0));
            const tm={
                cols:c,rows:r,tw:Math.max(1,+tileW||32),th:Math.max(1,+tileH||32),
                ox:+ox||0,oy:+oy||0,cells:new Uint16Array(c*r),
                palette:palette&&typeof palette==="object"?{...palette}:{1:"#475569",2:"#22c55e",3:"#f59e0b",4:"#38bdf8"},
                dirty:true,batches:[],
            };
            tilemaps.set(key,tm);
            return key;
        },
        set:(id,cx,cy,tile)=>{
            const tm=tilemaps.get(String(id||"map0"));if(!tm)return false;
            const x=cx|0,y=cy|0;if(x<0||y<0||x>=tm.cols||y>=tm.rows)return false;
            tm.cells[y*tm.cols+x]=Math.max(0,tile|0);tm.dirty=true;return true;
        },
        get:(id,cx,cy)=>{
            const tm=tilemaps.get(String(id||"map0"));if(!tm)return 0;
            const x=cx|0,y=cy|0;if(x<0||y<0||x>=tm.cols||y>=tm.rows)return 0;
            return tm.cells[y*tm.cols+x];
        },
        fill:(id,x0,y0,w,h,tile)=>{
            const tm=tilemaps.get(String(id||"map0"));if(!tm)return 0;
            const v=Math.max(0,tile|0);let n=0;
            const sx=Math.max(0,x0|0),sy=Math.max(0,y0|0),ex=Math.min(tm.cols,sx+Math.max(0,w|0)),ey=Math.min(tm.rows,sy+Math.max(0,h|0));
            for(let y=sy;y<ey;y++)for(let x=sx;x<ex;x++){tm.cells[y*tm.cols+x]=v;n++;}
            tm.dirty=true;return n;
        },
        load:(id,rowsOrStr,charMap=null)=>{
            const tm=tilemaps.get(String(id||"map0"));if(!tm)return 0;
            const lines=typeof rowsOrStr==="string"?rowsOrStr.replace(/\r/g,"").split("\n").filter(l=>l.length>0):Array.isArray(rowsOrStr)?rowsOrStr:[];
            const cmap=charMap||{"#":1,"G":2,"C":3,"W":4};
            let count=0;
            for(let y=0;y<Math.min(tm.rows,lines.length);y++){
                const row=lines[y];
                for(let x=0;x<Math.min(tm.cols,row.length);x++){
                    const ch=row[x];
                    const v=typeof ch==="number"?(ch|0):(cmap[ch]|0);
                    tm.cells[y*tm.cols+x]=Math.max(0,v);
                    if(v>0)count++;
                }
            }
            tm.dirty=true;return count;
        },
        draw:(id,camX=0,camY=0,viewW=W,viewH=H)=>{
            const tm=tilemaps.get(String(id||"map0"));if(!tm)return 0;
            const x0=Math.max(0,Math.floor((camX-tm.ox)/tm.tw));
            const y0=Math.max(0,Math.floor((camY-tm.oy)/tm.th));
            const x1=Math.min(tm.cols-1,Math.ceil((camX+viewW-tm.ox)/tm.tw));
            const y1=Math.min(tm.rows-1,Math.ceil((camY+viewH-tm.oy)/tm.th));
            if(x1<x0||y1<y0)return 0;
            const groups=new Map();let drawn=0;
            for(let y=y0;y<=y1;y++){
                const py=tm.oy+y*tm.th-camY;
                const rowOff=y*tm.cols;
                for(let x=x0;x<=x1;x++){
                    const t=tm.cells[rowOff+x];
                    if(!t)continue;
                    const col=tm.palette[t]||"#64748b";
                    let arr=groups.get(col);if(!arr){arr=[];groups.set(col,arr);}
                    arr.push(tm.ox+x*tm.tw-camX,py,tm.tw,tm.th,0);
                    drawn++;
                }
            }
            for(const [col,arr] of groups){
                const buf=new Float32Array(arr);
                if(native&&host&&host.rects)host.rects(buf,col);
                else for(let k=0;k+4<buf.length;k+=5)emit("rect",buf[k],buf[k+1],buf[k+2],buf[k+3],col,0);
            }
            return drawn;
        },
        bakePhysics:(id,solidTiles=null,opts={})=>{
            const tm=tilemaps.get(String(id||"map0"));if(!tm)return [];
            const solids=Array.isArray(solidTiles)?new Set(solidTiles.map(n=>n|0)):null;
            const isSolid=v=>solids?solids.has(v):v>0;
            const prefix=String(opts.prefix||`tm_${id}_`);
            const friction=opts.friction!=null?+opts.friction:0.6;
            const restitution=opts.restitution!=null?+opts.restitution:0;
            const created=[];
            let runIdx=0;
            for(let y=0;y<tm.rows;y++){
                let x=0;
                while(x<tm.cols){
                    if(!isSolid(tm.cells[y*tm.cols+x])){x++;continue;}
                    const sx=x;
                    while(x<tm.cols&&isSolid(tm.cells[y*tm.cols+x]))x++;
                    const w=(x-sx)*tm.tw, h=tm.th;
                    const cx=tm.ox+sx*tm.tw+w*0.5, cy=tm.oy+y*tm.th+h*0.5;
                    const bid=`${prefix}${runIdx++}`;
                    phys2dApi.body({id:bid,kind:"static",shape:"box",x:cx,y:cy,w,h,friction,restitution,tag:"tilemap"});
                    created.push(bid);
                }
            }
            return created;
        },
        info:(id)=>{
            const tm=tilemaps.get(String(id||"map0"));
            return tm?{cols:tm.cols,rows:tm.rows,tw:tm.tw,th:tm.th,ox:tm.ox,oy:tm.oy}:null;
        },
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
        input:inputApi,
        ui:uiApi,
        prof:profApi,
        level:levelApi,
        particles:particlesApi,
        tilemap:tilemapApi,
        material:(opts=null)=>emit("material",opts&&typeof opts==="object"?opts:null),
        pointLight:(x,y,z,color="#fff3d6",intensity=1.4,radius=14)=>emit("pointLight",x,y,z,color,intensity,radius),
        spotLight:(x,y,z,dx,dy,dz,color="#fff3d6",intensity=2.0,radius=18,outerDeg=32,innerDeg=18)=>emit("spotLight",x,y,z,dx,dy,dz,color,intensity,radius,outerDeg,innerDeg),
        sky:(opts=null)=>emit("sky",opts&&typeof opts==="object"?opts:null),
        tonemap:(mode="aces",exposure=1.0)=>emit("tonemap",String(mode||"aces"),Number(exposure)||1),
        postfx:(name,opts={})=>emit("postfx",String(name||"").slice(0,24),opts||{}),
        swim:(role,x,y,z,size,yaw=0,pitch=0,roll=0,phase=0)=>emit("swim",role,x,y,z,size,yaw,pitch,roll,phase),
        ellipsoid:(x,y,z,rx,ry,rz,color,yaw=0,pitch=0,roll=0)=>emit("ellipsoid",x,y,z,rx,ry,rz,color,yaw,pitch,roll),
        ortho:(x,y,z,tx,ty,tz,height=12)=>camera(x,y,z,tx,ty,tz,60,Math.max(.01,Math.min(20000,height))),
        actor:(id,x,y,z,opt={})=>emit("actor",String(id),x,y,z,valueOr(opt.yaw,0),valueOr(opt.height,1.82),valueOr(opt.runSpeed,0),valueOr(opt.weapon,"none"),!!opt.fire,valueOr(opt.color,"#556777")),
        light:(x,y,z,ambient=.45,fog="#8898B3",distance=0,shadowSpan=0)=>
            shadowSpan>0?emit("light",x,y,z,ambient,fog,distance,shadowSpan):emit("light",x,y,z,ambient,fog,distance),
        terrainCreate:(id,cols,rows,cell,ox,oz,heights,colors=null,waterY=0)=>
            native&&host&&host.terrain?!!host.terrain(String(id),cols|0,rows|0,+cell||1,+ox||0,+oz||0,heights,colors||null,+waterY||0):false,
        terrainDraw:(id,color="#ffffff")=>emit("terrain",String(id),color),
        grassCreate:(id,terrainId,seed=7,density=14,minH=0.26,maxH=0.52,bladeW=0.055,radius=68)=>
            native&&host&&host.grass?!!host.grass(String(id),String(terrainId),seed|0,+density||14,+minH||0.26,+maxH||0.52,+bladeW||0.055,+radius||68):false,
        grassDraw:(id,color="#ffffff",maxDist=68)=>emit("grass",String(id),color,+maxDist||68),
        water:(x,y,z,w,d,color="#ffffff",time=0,opacity=0.92,terrainId="")=>
            terrainId?emit("water",x,y,z,w,d,color,time,opacity,String(terrainId)):emit("water",x,y,z,w,d,color,time,opacity),
        slash:(x,y,z,r,span=2.45,width=0.65,yaw=0,pitch=0,roll=0,color="#7ff0d2",opacity=0.92)=>
            emit("slash",x,y,z,r,span,width,yaw,pitch,roll,color,opacity),
        ribbon:(x,y,z,r,height,turns=1.6,width=0.14,phase=0,color="#9cf8de",opacity=0.72)=>
            emit("ribbon",x,y,z,r,height,turns,width,phase,color,opacity),
        decal:(x,y,z,r,rot=0,kind="shadow",color="#1e2a4a",opacity=0.48,terrainId="")=>
            terrainId?emit("decal",x,y,z,r,rot,String(kind),color,opacity,String(terrainId)):emit("decal",x,y,z,r,rot,String(kind),color,opacity),
        box:(x,y,z,w,h,d,color,yaw=0,pitch=0,roll=0)=>emit("box",x,y,z,w,h,d,color,yaw,pitch,roll),
        boxes:native ? host.boxes
                     : (coords,color)=>{if(!coords||!coords.length)return;for(let k=0;k+5<coords.length;k+=6)emit("box",coords[k],coords[k+1],coords[k+2],coords[k+3],coords[k+4],coords[k+5],color,0,0,0);},
        sphere:(x,y,z,r,color)=>emit("sphere",x,y,z,r,color),
        spheres:native ? host.spheres
                       : (coords,color)=>{if(!coords||!coords.length)return;for(let k=0;k+3<coords.length;k+=4)emit("sphere",coords[k],coords[k+1],coords[k+2],coords[k+3],color);},
        cylinder:(x,y,z,r,h,color,yaw=0,pitch=0,roll=0)=>emit("cylinder",x,y,z,r,h,color,yaw,pitch,roll),
        cone:(x,y,z,r,h,color,yaw=0,pitch=0,roll=0)=>emit("cone",x,y,z,r,h,color,yaw,pitch,roll),
        ring3d:(x,y,z,r,h,color,yaw=0,pitch=0,roll=0)=>emit("ring3d",x,y,z,r,h,color,yaw,pitch,roll),
        model:(role,x,y,z,size,yaw=0,pitch=0,roll=0,anim=null)=>
            anim&&typeof anim==="object"
                ? emit("model",role,x,y,z,size,yaw,pitch,roll,valueOr(anim.clip,0),valueOr(anim.time,0),anim.loop!==false,anim.prevClip??null,valueOr(anim.prevTime,0),valueOr(anim.blend,1),anim.inPlace===true,anim.attach??null,anim.cloth??null)
                : emit("model",role,x,y,z,size,yaw,pitch,roll),
        modelFloor:(role,x,y,z,size,yaw=0,pitch=0,roll=0,anim=null)=>
            anim&&typeof anim==="object"
                ? emit("modelFloor",role,x,y,z,size,yaw,pitch,roll,valueOr(anim.clip,0),valueOr(anim.time,0),anim.loop!==false,anim.prevClip??null,valueOr(anim.prevTime,0),valueOr(anim.blend,1),anim.inPlace!==false,anim.attach??null,anim.cloth??null)
                : emit("modelFloor",role,x,y,z,size,yaw,pitch,roll),
        rect:native ? host.rect
                    : (x,y,w,h,color,r=0)=>emit("rect",x,y,w,h,color,r),
        rects:native ? host.rects
                    : (coords,color)=>{if(!coords||!coords.length)return;for(let k=0;k+4<coords.length;k+=5)emit("rect",coords[k],coords[k+1],coords[k+2],coords[k+3],color,coords[k+4]);},
        circles:native ? host.circles
                    : (coords,color)=>{if(!coords||!coords.length)return;for(let k=0;k+2<coords.length;k+=3)emit("circle",coords[k],coords[k+1],coords[k+2],color);},
        strokeRect:(x,y,w,h,color,r=0,width=2)=>emit("strokeRect",x,y,w,h,color,r,width),
        gradient:(x,y,w,h,a,b,angle=90,r=0)=>
            Array.isArray(a)?emit("gradient",x,y,w,h,a,b??90,angle??0):emit("gradient",x,y,w,h,a,b,angle,r),
        shadow:(x,y,w,h,r=0,blur=12,color="#0a0f1a66")=>emit("shadow",x,y,w,h,r,blur,color),
        path:(d,x,y,size=24,fill="#ffffff",stroke="",width=1.8,viewbox=24)=>
            emit("path",String(d).slice(0,512),x,y,size,fill||"",stroke||"",width,viewbox),
        circleFill:(x,y,r,frac,color)=>emit("circleFill",x,y,r,frac,color),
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
        text:(label,x,y,size=18,color="#ffffff",align="left",weight=620,shadow="")=>
            shadow?emit("text",String(label).slice(0,96),x,y,size,color,align,weight,shadow):emit("text",String(label).slice(0,96),x,y,size,color,align,weight),
        sprite:(role,x,y,w,h=w,angle=0,mirror=false,mask="")=>
            mask?emit("sprite",String(role).slice(0,40),x,y,w,h,angle,!!mirror,mask):emit("sprite",String(role).slice(0,40),x,y,w,h,angle,!!mirror),
        sprites:native ? host.sprites
                       : (role,coords)=>{if(!coords||!coords.length)return;const rr=String(role).slice(0,40);for(let k=0;k+4<coords.length;k+=5)emit("sprite",rr,coords[k],coords[k+1],coords[k+2],coords[k+3],coords[k+4],false);},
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
        const input = attachInputHelpers({ down: empty, hit: empty, mx: 0, my: 0, dx: 0, dy: 0, fire: false, click: false, rmb: false, wheel: 0, touch: false, pose: defaultPose, pads: [] });
        return function(dt, mx, my, dx, dy, fire, click, down, hit, pads, rmb, wheel) {
            stepTweens(dt);
            input.mx = mx;
            input.my = my;
            input.dx = dx;
            input.dy = dy;
            input.fire = fire;
            input.click = click;
            input.rmb = !!rmb;
            input.wheel = Number(wheel) || 0;
            input.down = down || empty;
            input.hit = hit || empty;
            input.pads = Array.isArray(pads) ? pads : [];
            input.xr = xrActiveFlag ? (xrCall("pose", {}) || defaultXr) : defaultXr;
            input.touch = false;
            step(dt, input, gfx);
        };
    }
    const tick = function(dt, keys, observe) {
        stepTweens(dt);
        if(webProfHist.length>=120)webProfHist.shift();
        webProfHist.push(Math.max(0.1,dt*1000));
        for(const k in webProfTimes)delete webProfTimes[k];
        output.length=0;
        calls=0;
        const input=attachInputHelpers(decode(keys));
        input.touch=!!input.touch;
        if(!input.pose)input.pose={yaw:0,pitch:0,roll:0,available:false};
        step(dt,observe ? observe(input) : input,gfx);
        return encode([output,done]);
    };
    tick.touch = step.touch;
    return tick;
})()