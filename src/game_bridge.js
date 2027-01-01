// Restricted immediate-mode drawing surface. Coordinates are logical world units.
// Game state lives inside the project's closure and survives between frames.
(() => {
    "use strict";
    const encode = JSON.stringify, decode = JSON.parse;
    const output = [];
    const native = __NOVA_NATIVE__;
    const host = native ? globalThis.__nova_host : null;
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
    const gfx=Object.freeze({
        width:W, height:H, has:role=>art.has(role), ray,
        camera,project,unprojectY,param,sweepCircle,loft,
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
        model:(role,x,y,z,size,yaw=0,pitch=0,roll=0)=>emit("model",role,x,y,z,size,yaw,pitch,roll),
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
        const input = { down: empty, hit: empty, mx: 0, my: 0, dx: 0, dy: 0, fire: false, click: false, touch: false };
        return function(dt, mx, my, dx, dy, fire, click, down, hit) {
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
        output.length=0;
        calls=0;
        const input=decode(keys);
        input.touch=!!input.touch;
        step(dt,observe ? observe(input) : input,gfx);
        return encode([output,done]);
    };
    tick.touch = step.touch;
    return tick;
})()
