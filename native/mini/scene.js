// Depth-tested layer between the backdrop and HUD. It uses the same logical
// focal length and axes as gfx.project in the game bridge. Uses WebGL2 PCF
// soft directional shadows when supported, falling back cleanly to WebGL1.
function scene3D(canvas, decode, textures = []) {
  const opts = { alpha: true, antialias: true, preserveDrawingBuffer: true };
  let gl;
  try {
    gl = canvas.getContext("webgl2", opts);
  } catch {
    // Some mini game hosts throw for unknown contexts instead of returning null.
    gl = null;
  }
  const isGL2 = !!gl;
  if (!gl) gl = canvas.getContext("webgl", opts);
  if (!gl) throw Error("设备未提供 WebGL，无法运行 3D 游戏");

  function linkProgram(vsSrc, fsSrc) {
    const prog = gl.createProgram();
    for (const [type, src] of [
      [gl.VERTEX_SHADER, vsSrc],
      [gl.FRAGMENT_SHADER, fsSrc],
    ]) {
      const sh = gl.createShader(type);
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(sh));
      gl.attachShader(prog, sh);
      gl.deleteShader(sh);
    }
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(prog));
    return prog;
  }

  // Use the same 17 stations as the Jian skin. Both shadow and main passes
  // bend in normalized model coordinates after the per-part transform.
  const swimShader = `
      uniform vec2 swim;
      vec3 offsetAt(float t){
        float f=max(0.,(t-.2)/.8);
        float a=swim.x-5.5*t;
        return vec3(.025*pow(abs(sin(a)),2.),.068*sin(a),.143*cos(a))*f*f;
      }
      vec3 turn(vec3 v,vec3 axis, float cosine){
        return v+cross(axis,v)+cross(axis,cross(axis,v))/(1.+cosine);
      }
      vec3 joint(vec3 p,float t){
        vec3 center=vec3(.5-t,0.,0.);
        vec3 slope=(offsetAt(t+.001)-offsetAt(t-.001))/.002;
        vec3 dir=normalize(vec3(1.,0.,0.)-slope);
        return center+offsetAt(t)+turn(p-center,vec3(0.,-dir.z,dir.y),dir.x);
      }
      vec3 worldPoint(vec3 p) {
        if(swim.y<=0.)return (root*part*vec4(p,1.)).xyz;
        vec3 unitPos=(part*vec4(p,1.)).xyz/swim.y;
        float j=clamp(.5-unitPos.x,0.,1.)*16.;
        float first=min(15.,floor(j));
        vec3 onSpine=mix(joint(unitPos,first/16.),joint(unitPos,(first+1.)/16.),j-first);
        return (root*vec4(onSpine*swim.y,1.)).xyz;
      }
  `;
  let shadowProg = null,
    shadowFBO = null,
    shadowTex = null;
  const SHADOW_SIZE = 1024;
  if (isGL2) {
    shadowProg = linkProgram(
      `#version 300 es
      layout(location=0) in vec3 pos;
      uniform mat4 root,part;
      ${swimShader}
      uniform vec3 lEye,lSide,lUp,lFwd;
      uniform float lSpan;
      void main(){
        vec3 wp=worldPoint(pos)-lEye;
        gl_Position=vec4(dot(wp,lSide)/lSpan,dot(wp,lUp)/lSpan,(dot(wp,lFwd)-52.)/50.,1.);
      }`,
      `#version 300 es
      precision mediump float;
      void main(){}`
    );
    shadowTex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, shadowTex);
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.DEPTH_COMPONENT24,
      SHADOW_SIZE,
      SHADOW_SIZE,
      0,
      gl.DEPTH_COMPONENT,
      gl.UNSIGNED_INT,
      null
    );
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    shadowFBO = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, shadowFBO);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, shadowTex, 0);
    gl.drawBuffers([gl.NONE]);
    gl.readBuffer(gl.NONE);
    if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
      gl.deleteFramebuffer(shadowFBO);
      gl.deleteTexture(shadowTex);
      gl.deleteProgram(shadowProg);
      shadowFBO = shadowTex = shadowProg = null;
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  }

  const program = linkProgram(
    shadowFBO
      ? `#version 300 es
      layout(location=0) in vec3 pos;
      layout(location=1) in vec3 normal;
      layout(location=2) in vec3 tint;
      layout(location=3) in vec2 uv;
      uniform mat4 root,part;
      ${swimShader}
      uniform vec3 eye,side,up,forward,base,lEye,lSide,lUp,lFwd;
      uniform vec2 lens;
      uniform bool ortho;
      uniform float lSpan;
      out vec3 N,C,LND,VD,WP;
      out vec2 UV;
      out float Z;
      void main(){
        mat4 m=root*part;
        vec3 wp=worldPoint(pos);
        WP=wp;
        VD=eye-wp;
        UV=uv;
        vec3 q=wp-eye;
        float z=dot(q,forward);
        vec2 xy=vec2(dot(q,side),dot(q,up))*lens;
        gl_Position=ortho?vec4(xy,2.*(z-.035)/(1500.-.035)-1.,1.):vec4(xy,1.00004667*z-.07000163,z);
        mat3 a=mat3(m);
        N=normalize(mat3(cross(a[1],a[2]),cross(a[2],a[0]),cross(a[0],a[1]))*normal);
        vec3 lq=wp-lEye;
        LND=vec3(dot(lq,lSide)/lSpan,dot(lq,lUp)/lSpan,(dot(lq,lFwd)-52.)/50.)*0.5+0.5;
        C=base*tint;
        Z=z;
      }`
      : `
      attribute vec3 pos,normal,tint;
      attribute vec2 uv;
      uniform mat4 root,part;
      ${swimShader}
      uniform vec3 eye,side,up,forward,base;
      uniform vec2 lens;
      uniform bool ortho;
      varying vec3 N,C,VD;
      varying vec2 UV;
      varying float Z;
      void main(){
        mat4 m=root*part;
        vec3 wp=worldPoint(pos);
        VD=eye-wp;
        UV=uv;
        vec3 q=wp-eye;
        float z=dot(q,forward);
        vec2 xy=vec2(dot(q,side),dot(q,up))*lens;
        gl_Position=ortho?vec4(xy,2.*(z-.035)/(1500.-.035)-1.,1.):vec4(xy,1.00004667*z-.07000163,z);
        mat3 a=mat3(m);
        N=normalize(mat3(cross(a[1],a[2]),cross(a[2],a[0]),cross(a[0],a[1]))*normal);
        C=base*tint;
        Z=z;
      }`,
    shadowFBO
      ? `#version 300 es
      precision highp float;
      uniform vec3 sun,haze;
      uniform float ambient,farFog;
      uniform highp sampler2D shadowMap;
      uniform sampler2D albedoTex;
      uniform int hasTex;
      uniform vec4 pbr;
      uniform vec4 uLp[4],uLc[4],uLd[4];
      uniform int uLn;
      uniform vec2 uTm;
      in vec3 N,C,LND,VD,WP;
      in vec2 UV;
      in float Z;
      out vec4 fragColor;
      vec3 aces(vec3 x){return clamp((x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14),0.,1.);}
      float pcf(vec3 p,vec3 n,vec3 l){
        if(p.z<0.||p.z>1.||p.x<0.002||p.x>0.998||p.y<0.002||p.y>0.998)return 0.;
        float bias=max(0.003*(1.-dot(n,l)),0.001);
        float sh=0.,tx=1./${SHADOW_SIZE}.;
        for(int x=-1;x<=1;x++)for(int y=-1;y<=1;y++){
          sh+=(p.z-bias>texture(shadowMap,p.xy+vec2(x,y)*tx).r)?1.:0.;
        }
        return (sh/9.)*0.42;
      }
      void main(){
        vec3 n=normalize(N),l=normalize(sun);
        vec4 texel=hasTex>0?texture(albedoTex,UV):vec4(1.);
        vec3 baseCol=C*texel.rgb;
        float d=max(0.,dot(n,l));
        float sh=pcf(LND,n,l);
        vec3 c;
        if(pbr.x<=0.001&&pbr.y>=0.99&&pbr.z<=0.001){
          c=baseCol*(ambient+(1.1-ambient)*d*(1.-sh));
        }else{
          vec3 v=normalize(VD);
          vec3 h=normalize(l+v);
          float met=clamp(pbr.x,0.,1.),rgh=clamp(pbr.y,0.06,1.);
          float shin=mix(96.,4.,rgh*rgh);
          float spec=pow(max(0.,dot(n,h)),shin)*(0.15+0.85*(1.-rgh))*(1.-sh);
          float fres=pow(1.-max(0.,dot(n,v)),4.)*(0.04+0.4*met)*(1.-rgh);
          vec3 diff=baseCol*(1.-met*0.7)*(ambient+(1.1-ambient)*d*(1.-sh));
          vec3 specCol=mix(vec3(1.),baseCol,met)*(spec+fres);
          c=diff+specCol+baseCol*pbr.z;
        }
        for(int i=0;i<4;i++){
          if(i>=uLn)break;
          vec3 toL=uLp[i].xyz-WP;
          float dist=length(toL);
          float rad=max(uLp[i].w,0.01);
          if(dist<rad){
            vec3 ld=toL/max(dist,0.001);
            float ndl=max(0.,dot(n,ld));
            float t=1.-dist/rad;
            float att=t*t*uLc[i].w;
            if(uLd[i].w>0.){
              float cone=dot(-ld,uLd[i].xyz);
              att*=smoothstep(uLd[i].w,min(0.999,uLd[i].w+0.12),cone);
            }
            c+=baseCol*uLc[i].rgb*ndl*att;
          }
        }
        if(uTm.x>0.5){c=aces(c*uTm.y);}
        float f=farFog>0.?smoothstep(0.32*farFog,farFog,Z):0.;
        fragColor=vec4(mix(c,haze,f),clamp(texel.a*pbr.w,0.,1.));
      }`
      : `
      precision mediump float;
      uniform vec3 sun,haze;
      uniform float ambient,farFog;
      uniform sampler2D albedoTex;
      uniform int hasTex;
      uniform vec4 pbr;
      varying vec3 N,C,VD;
      varying vec2 UV;
      varying float Z;
      void main(){
        vec3 n=normalize(N),l=normalize(sun);
        vec4 texel=hasTex>0?texture2D(albedoTex,UV):vec4(1.);
        vec3 baseCol=C*texel.rgb;
        float d=max(0.,dot(n,l));
        vec3 c;
        if(pbr.x<=0.001&&pbr.y>=0.99&&pbr.z<=0.001){
          c=baseCol*(ambient+(1.1-ambient)*d);
        }else{
          vec3 v=normalize(VD);
          vec3 h=normalize(l+v);
          float met=clamp(pbr.x,0.,1.),rgh=clamp(pbr.y,0.06,1.);
          float spec=pow(max(0.,dot(n,h)),mix(64.,4.,rgh*rgh))*(0.15+0.85*(1.-rgh));
          c=baseCol*(1.-met*0.7)*(ambient+(1.1-ambient)*d)+mix(vec3(1.),baseCol,met)*spec+baseCol*pbr.z;
        }
        float f=farFog>0.?smoothstep(0.32*farFog,farFog,Z):0.;
        gl_FragColor=vec4(mix(c,haze,f),clamp(texel.a*pbr.w,0.,1.));
      }`
  );
  gl.useProgram(program);
  gl.enable(gl.DEPTH_TEST);
  gl.depthFunc(gl.LEQUAL);
  const loc = {},
    shLoc = shadowProg ? {} : null,
    shapes = new Map(),
    uvBufs = new Map(),
    glTex = new Map(),
    actors = new Map();
  for (const k of [
    "root",
    "part",
    "eye",
    "side",
    "up",
    "forward",
    "lens",
    "ortho",
    "swim",
    "sun",
    "ambient",
    "haze",
    "farFog",
    "base",
    "lEye",
    "lSide",
    "lUp",
    "lFwd",
    "lSpan",
    "shadowMap",
    "albedoTex",
    "hasTex",
    "pbr",
    "uLn",
    "uTm",
  ])
    loc[k] = gl.getUniformLocation(program, k);
  loc.uLp = gl.getUniformLocation(program, "uLp");
  loc.uLc = gl.getUniformLocation(program, "uLc");
  loc.uLd = gl.getUniformLocation(program, "uLd");
  if (shLoc) {
    for (const k of ["root", "part", "swim", "lEye", "lSide", "lUp", "lFwd", "lSpan"])
      shLoc[k] = gl.getUniformLocation(shadowProg, k);
  }
  for (const k of ["pos", "normal", "tint"]) {
    loc[k] = gl.getAttribLocation(program, k);
    gl.enableVertexAttribArray(loc[k]);
  }
  loc.uv = gl.getAttribLocation(program, "uv");
  if (loc.uv >= 0) {
    gl.disableVertexAttribArray(loc.uv);
    gl.vertexAttrib2f(loc.uv, 0, 0);
  }
  const unit = ([x, y, z]) => {
    const d = Math.hypot(x, y, z) || 1;
    return [x / d, y / d, z / d];
  };
  const cross = ([a, b, c], [x, y, z]) => unit([b * z - c * y, c * x - a * z, a * y - b * x]);
  function rgb(s) {
    if (Array.isArray(s)) return s;
    s = s.slice(1, 7);
    if (s.length === 3) s = s.replace(/./g, (x) => x + x);
    const n = parseInt(s, 16);
    return [(n >> 16) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
  }
  function matrix(x, y, z, w, h, d, yaw = 0, pitch = 0, roll = 0) {
    const a = Math.cos(yaw),
      b = Math.sin(yaw),
      u = Math.cos(pitch),
      v = Math.sin(pitch),
      m = Math.cos(roll),
      n = Math.sin(roll);
    return [
      w * (a * m + b * v * n),
      w * u * n,
      w * (a * v * n - b * m),
      0,
      h * (b * v * m - a * n),
      h * u * m,
      h * (a * v * m + b * n),
      0,
      d * b * u,
      -d * v,
      d * a * u,
      0,
      x,
      y,
      z,
      1,
    ];
  }
  const identity = matrix(0, 0, 0, 1, 1, 1);
  function buffer(type, items) {
    const b = gl.createBuffer();
    gl.bindBuffer(type, b);
    gl.bufferData(type, items, gl.STATIC_DRAW);
    return b;
  }
  function uploadPrimitive(a, idx) {
    return {
      v: buffer(gl.ARRAY_BUFFER, new Float32Array(a)),
      i: buffer(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(idx)),
      count: idx.length,
      type: gl.UNSIGNED_SHORT,
    };
  }
  function primitive(kind) {
    const a = [],
      idx = [];
    if (kind === "sphere") {
      for (let j = 0; j <= 10; j++)
        for (let i = 0; i <= 16; i++) {
          const u = (i * Math.PI) / 8,
            v = (j * Math.PI) / 10,
            p = [Math.cos(u) * Math.sin(v), Math.cos(v), Math.sin(u) * Math.sin(v)];
          a.push(...p, ...p);
          const k = j * 17 + i;
          if (j < 10 && i < 16) idx.push(k, k + 1, k + 17, k + 17, k + 1, k + 18);
        }
    } else if (kind === "cylinder") {
      const seg = 20;
      for (let i = 0; i <= seg; i++) {
        const ang = (i * Math.PI * 2) / seg,
          c = Math.cos(ang),
          s = Math.sin(ang);
        a.push(c * 0.5, 0.5, s * 0.5, c, 0, s, c * 0.5, -0.5, s * 0.5, c, 0, s);
      }
      for (let i = 0; i < seg; i++) {
        const k = i * 2;
        idx.push(k, k + 2, k + 1, k + 1, k + 2, k + 3);
      }
      for (const [y, ny] of [
        [0.5, 1],
        [-0.5, -1],
      ]) {
        const center = a.length / 6;
        a.push(0, y, 0, 0, ny, 0);
        for (let i = 0; i <= seg; i++) {
          const ang = (i * Math.PI * 2) / seg;
          a.push(Math.cos(ang) * 0.5, y, Math.sin(ang) * 0.5, 0, ny, 0);
        }
        for (let i = 0; i < seg; i++)
          idx.push(
            center,
            ny > 0 ? center + 2 + i : center + 1 + i,
            ny > 0 ? center + 1 + i : center + 2 + i
          );
      }
    } else if (kind === "cone") {
      const seg = 18,
        slope = 1 / Math.sqrt(1.25);
      for (let i = 0; i <= seg; i++) {
        const ang = (i * Math.PI * 2) / seg,
          c = Math.cos(ang),
          s = Math.sin(ang);
        const nx = c * slope,
          ny = 0.5 * slope,
          nz = s * slope;
        a.push(0, 0.5, 0, nx, ny, nz, c * 0.5, -0.5, s * 0.5, nx, ny, nz);
      }
      for (let i = 0; i < seg; i++) {
        const k = i * 2;
        idx.push(k, k + 3, k + 1);
      }
      const center = a.length / 6;
      a.push(0, -0.5, 0, 0, -1, 0);
      for (let i = 0; i <= seg; i++) {
        const ang = (i * Math.PI * 2) / seg;
        a.push(Math.cos(ang) * 0.5, -0.5, Math.sin(ang) * 0.5, 0, -1, 0);
      }
      for (let i = 0; i < seg; i++) idx.push(center, center + 1 + i, center + 2 + i);
    } else if (kind === "ring3d") {
      const seg = 28,
        inner = 0.78;
      for (const [y, ny] of [
        [0.5, 1],
        [-0.5, -1],
      ]) {
        const base = a.length / 6;
        for (let i = 0; i <= seg; i++) {
          const ang = (i * Math.PI * 2) / seg,
            c = Math.cos(ang),
            s = Math.sin(ang);
          a.push(c, y, s, 0, ny, 0, c * inner, y, s * inner, 0, ny, 0);
        }
        for (let i = 0; i < seg; i++) {
          const k = base + i * 2;
          if (ny < 0) idx.push(k, k + 2, k + 1, k + 1, k + 2, k + 3);
          else idx.push(k, k + 1, k + 2, k + 1, k + 3, k + 2);
        }
      }
      // Match the native ring's outer and inner walls, including face orientation.
      for (const [radius, sign] of [
        [1, 1],
        [inner, -1],
      ]) {
        const base = a.length / 6;
        for (let i = 0; i <= seg; i++) {
          const ang = (i * Math.PI * 2) / seg,
            c = Math.cos(ang),
            s = Math.sin(ang);
          for (const y of [0.5, -0.5]) a.push(c * radius, y, s * radius, c * sign, 0, s * sign);
        }
        for (let i = 0; i < seg; i++) {
          const k = base + i * 2;
          if (sign > 0) idx.push(k, k + 2, k + 1, k + 1, k + 2, k + 3);
          else idx.push(k, k + 1, k + 2, k + 1, k + 3, k + 2);
        }
      }
    } else {
      for (let axis = 0; axis < 3; axis++)
        for (const sign of [-1, 1]) {
          const k = a.length / 6;
          for (let i = 0; i < 4; i++) {
            const p = [0, 0, 0];
            p[axis] = sign;
            const normal = p.slice();
            p[(axis + 1) % 3] = i & 1 ? 1 : -1;
            p[(axis + 2) % 3] = i & 2 ? 1 : -1;
            a.push(...p.map((x) => x * 0.5), ...normal);
          }
          idx.push(k, k + 2, k + 1, k + 1, k + 2, k + 3);
        }
    }
    return uploadPrimitive(a, idx);
  }
  const cube = primitive("box"),
    ball = primitive("sphere"),
    cyl = primitive("cylinder"),
    cone = primitive("cone"),
    ring = primitive("ring3d");
  const loftCache = new Map();
  function loft(rows) {
    const key = JSON.stringify(rows);
    if (loftCache.has(key)) return loftCache.get(key);
    if (loftCache.size >= 96) {
      for (const shape of loftCache.values()) {
        gl.deleteBuffer(shape.v);
        gl.deleteBuffer(shape.i);
      }
      loftCache.clear();
      active = null;
    }
    const a = [],
      idx = [],
      sides = 16;
    for (let i = 0; i < rows.length; i++) {
      const [z, xr, yr, cx, cy] = rows[i];
      for (let j = 0; j < sides; j++) {
        const theta = (j * 2 * Math.PI) / sides,
          c = Math.cos(theta),
          s = Math.sin(theta);
        const at = (r) => [r[3] + c * r[1], r[4] + s * r[2], r[0]];
        const prev = at(rows[Math.max(0, i - 1)]),
          next = at(rows[Math.min(rows.length - 1, i + 1)]);
        const tangent = [-xr * s, yr * c, 0],
          along = next.map((x, k) => x - prev[k]);
        a.push(cx + xr * c, cy + yr * s, z, ...cross(tangent, along));
        if (i + 1 < rows.length) {
          const x = i * sides + j,
            y = i * sides + ((j + 1) % sides);
          idx.push(x, y, x + sides, y, y + sides, x + sides);
        }
      }
    }
    for (const i of [0, rows.length - 1]) {
      const start = a.length / 6,
        r = rows[i],
        nz = i === 0 ? -1 : 1;
      a.push(r[3], r[4], r[0], 0, 0, nz);
      for (let j = 0; j < sides; j++) {
        let k = (i * sides + j) * 6;
        a.push(a[k], a[k + 1], a[k + 2], 0, 0, nz);
        const x = start + j + 1,
          y = start + ((j + 1) % sides) + 1;
        idx.push(start, i === 0 ? y : x, i === 0 ? x : y);
      }
    }
    const geom = uploadPrimitive(a, idx);
    loftCache.set(key, geom);
    return geom;
  }
  function mesh(id) {
    if (!shapes.has(id)) {
      const bytes = decode(data.shapes[id]),
        n = new DataView(bytes).getUint32(0, true),
        size = n > 65535 ? 4 : 2;
      if (size === 4 && !isGL2 && !gl.getExtension("OES_element_index_uint")) throw Error("请精简模型网格");
      const start = 4 + n * 20;
      shapes.set(id, {
        v: buffer(gl.ARRAY_BUFFER, new Uint8Array(bytes, 4, 20 * n)),
        i: buffer(gl.ELEMENT_ARRAY_BUFFER, new Uint8Array(bytes, start)),
        type: size === 4 ? gl.UNSIGNED_INT : gl.UNSIGNED_SHORT,
        count: (bytes.byteLength - start) / size,
        packed: true,
      });
    }
    return shapes.get(id);
  }
  function uvBuffer(id) {
    if (!uvBufs.has(id) && data.uvs && data.uvs[id]) {
      const raw = decode(data.uvs[id]);
      uvBufs.set(id, buffer(gl.ARRAY_BUFFER, new Uint8Array(raw)));
    }
    return uvBufs.get(id) || null;
  }
  function textureObj(id) {
    if (!glTex.has(id) && textures && textures[id]) {
      const t = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, textures[id]);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      glTex.set(id, t);
    }
    return glTex.get(id) || null;
  }
  let active,
    activeUv = null,
    depthPass = false;
  function bindShape(shape, uvId = null) {
    const uv = uvId != null && !depthPass ? uvBuffer(uvId) : null;
    if (active === shape && activeUv === uv) return;
    active = shape;
    activeUv = uv;
    gl.bindBuffer(gl.ARRAY_BUFFER, shape.v);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, shape.i);
    const stride = shape.packed ? 20 : 24;
    gl.vertexAttribPointer(loc.pos, 3, gl.FLOAT, false, stride, 0);
    if (!depthPass) {
      gl.vertexAttribPointer(loc.normal, 3, shape.packed ? gl.BYTE : gl.FLOAT, !!shape.packed, stride, 12);
      if (shape.packed) {
        gl.enableVertexAttribArray(loc.tint);
        gl.vertexAttribPointer(loc.tint, 3, gl.UNSIGNED_BYTE, true, 20, 15);
      } else {
        gl.disableVertexAttribArray(loc.tint);
        gl.vertexAttrib3f(loc.tint, 1, 1, 1);
      }
      if (loc.uv >= 0) {
        if (uv) {
          gl.bindBuffer(gl.ARRAY_BUFFER, uv);
          gl.enableVertexAttribArray(loc.uv);
          gl.vertexAttribPointer(loc.uv, 2, gl.FLOAT, false, 8, 0);
        } else {
          gl.disableVertexAttribArray(loc.uv);
          gl.vertexAttrib2f(loc.uv, 0, 0);
        }
      }
    }
  }
  let matOverride = null;
  function draw(shape, part, tone, extra = null) {
    bindShape(shape, extra && extra.uv != null ? extra.uv : null);
    if (depthPass) {
      gl.uniformMatrix4fv(shLoc.part, false, part);
    } else {
      gl.uniformMatrix4fv(loc.part, false, part);
      gl.uniform3fv(loc.base, rgb(tone));
      const pbr = matOverride || (extra && extra.pbr ? extra.pbr : [0, 1, 0, 1]);
      if (loc.pbr) gl.uniform4f(loc.pbr, pbr[0], pbr[1], pbr[2], pbr[3]);
      const tex = extra && extra.tex != null ? textureObj(extra.tex) : null;
      if (tex && loc.albedoTex) {
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, tex);
        gl.uniform1i(loc.albedoTex, 1);
        gl.uniform1i(loc.hasTex, 1);
      } else if (loc.hasTex) {
        gl.uniform1i(loc.hasTex, 0);
      }
      const translucent = pbr[3] < 0.99;
      if (translucent) {
        gl.enable(gl.BLEND);
        gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      }
      gl.drawElements(gl.TRIANGLES, shape.count, shape.type, 0);
      if (translucent) gl.disable(gl.BLEND);
      return;
    }
    gl.drawElements(gl.TRIANGLES, shape.count, shape.type, 0);
  }
  function setRoot(m) {
    gl.uniformMatrix4fv(depthPass ? shLoc.root : loc.root, false, m);
  }
  function actorPose(c, dt, advance) {
    const [, id, x, y, z, yaw, height, run, weapon, fire, tone] = c;
    const size = Math.max(0.25, Math.min(8, height)) / 1.82;
    const a = actors.get(id) || { x, z, phase: 0, speed: 0, lean: 0 };
    if (advance) {
      const dx = x - a.x,
        dz = z - a.z;
      const speed = Math.min(
        12,
        Math.hypot(dx / dt - run * Math.sin(yaw), dz / dt - run * Math.cos(yaw)) / size
      );
      a.phase = (a.phase + dt * Math.min(3.1, 0.78 + speed * 0.25) * Math.min(1, speed / 1.25)) % 1;
      a.speed = speed;
      a.lean = Math.max(-0.2, Math.min(0.2, (-dx / dt) * 0.025));
      a.x = x;
      a.z = z;
      actors.set(id, a);
    }
    const rig = data.rigs[weapon === "rifle" ? 1 : 0],
      pose = rig.poses[a.speed > 0.16 ? 1 + Math.floor(16 * a.phase) : 0];
    setRoot(matrix(x, y, z, size, size, size, yaw, 0, a.lean));
    for (let i = 0; i < pose.length; i++) {
      const [round, color] = rig.parts[i],
        m = pose[i].map((v) => v / 10000);
      draw(
        round ? ball : cube,
        [...m.slice(0, 3), 0, ...m.slice(3, 6), 0, ...m.slice(6, 9), 0, ...m.slice(9), 1],
        color[0] === 0 && color[1] === 1 && color[2] === 0 ? tone : color
      );
    }
    if (!depthPass && weapon === "rifle" && fire)
      draw(ball, matrix(0.148, 1.38, -1.39, 0.07, 0.065, 0.17), "#ffbc37");
  }
  function emitGeometry(commands, dt, advance) {
    const live = new Set();
    const wave = depthPass ? shLoc.swim : loc.swim;
    gl.uniform2f(wave, 0, 0);
    setRoot(identity);
    matOverride = null;
    for (const c of commands) {
      const k = c[0];
      if (k === "material") {
        const m = c[1];
        matOverride = m && typeof m === "object"
          ? [Number(m.metallic ?? 0), Number(m.roughness ?? 0.55), Number(m.emission ?? 0), Number(m.opacity ?? 1)]
          : null;
      } else if (k === "box") draw(cube, matrix(...c.slice(1, 7), ...c.slice(8)), c[7]);
      else if (k === "loft") draw(loft(c[4]), matrix(c[1], c[2], c[3], 1, 1, 1, c[6], c[7], c[8]), c[5]);
      else if (k === "ellipsoid") draw(ball, matrix(...c.slice(1, 7), ...c.slice(8)), c[7]);
      else if (k === "sphere" && c[4] > 0) draw(ball, matrix(c[1], c[2], c[3], c[4], c[4], c[4]), c[5]);
      else if (k === "cylinder" && c[4] > 0 && c[5] > 0)
        draw(cyl, matrix(c[1], c[2], c[3], c[4] * 2, c[5], c[4] * 2, c[7], c[8], c[9]), c[6]);
      else if (k === "cone" && c[4] > 0 && c[5] > 0)
        draw(cone, matrix(c[1], c[2], c[3], c[4] * 2, c[5], c[4] * 2, c[7], c[8], c[9]), c[6]);
      else if (k === "ring3d" && c[4] > 0 && c[5] > 0)
        draw(ring, matrix(c[1], c[2], c[3], c[4], c[5], c[4], c[7], c[8], c[9]), c[6]);
      else if (k === "actor") {
        live.add(c[1]);
        actorPose(c, dt, advance);
        setRoot(identity);
      } else if (k === "water") {
        const prev = matOverride;
        matOverride = [0.06, 0.08, 0.05, Number(c[8] ?? 0.78)];
        draw(cube, matrix(c[1], c[2] - 0.06, c[3], c[4], 0.12, c[5], 0, 0, 0), c[6] || "#2e96b8");
        matOverride = prev;
      } else if (k === "model" || k === "modelFloor" || k === "swim") {
        const model = data.files[data.roles[c[1]]];
        if (!model || !model.mesh) continue;
        const sc = c[5] / model.scale;
        if (k === "swim" && model.scale === 258) gl.uniform2f(wave, c[9], model.scale);
        setRoot(matrix(c[2], c[3], c[4], sc, sc, sc, c[6], c[7], c[8]));
        let animMats = null,
          animShapes = null;
        if ((k === "model" || k === "modelFloor") && c.length > 9 && Array.isArray(model.anims) && model.anims.length) {
          const sel = c[9],
            rawT = Number(c[10]) || 0,
            loop = c[11] !== false;
          const clip =
            typeof sel === "string"
              ? model.anims.find((a) => a.name === sel || a.name.toLowerCase() === sel.toLowerCase()) || model.anims[0]
              : model.anims[Math.max(0, Math.min(model.anims.length - 1, sel | 0))] || model.anims[0];
          if (clip && clip.frames && clip.frames.length) {
            const dur = clip.duration || 0;
            const t = dur > 0 ? (loop ? ((rawT % dur) + dur) % dur : Math.max(0, Math.min(dur, rawT))) : 0;
            const fi = dur > 0 ? Math.min(clip.frames.length - 1, Math.round((t / dur) * (clip.frames.length - 1))) : 0;
            animMats = clip.frames[fi];
            if (clip.shapes && clip.shapes[fi]) animShapes = clip.shapes[fi];
          }
        }
        for (let pi = 0; pi < model.mesh.parts.length; pi++) {
          const p = model.mesh.parts[pi];
          const sid = animShapes && animShapes[pi] != null ? animShapes[pi] : p[0];
          const mat = animMats && animMats[pi] ? animMats[pi] : p[1];
          draw(mesh(sid), mat, p[3], p[4] || null);
        }
        if (k === "swim") gl.uniform2f(wave, 0, 0);
        setRoot(identity);
      }
    }
    if (advance) for (const id of actors.keys()) if (!live.has(id)) actors.delete(id);
  }
  return function paint(commands, camera, dt) {
    const [, x, y, z, tx, ty, tz, fov, ortho] = camera;
    const forward = unit([tx - x, ty - y, tz - z]),
      side = cross(forward, Math.abs(forward[1]) > 0.999 ? [0, 0, -1] : [0, 1, 0]);
    const lens = ortho ? 2 / ortho : 1 / Math.tan((Math.max(18, Math.min(110, fov)) * Math.PI) / 360);
    const light = commands.find((c) => c[0] === "light") || ["light", -0.5, 0.9, 0.4, 0.44, "#8898b3", 0];
    const sunDir = unit(light.slice(1, 4));
    const useShadow = !!(isGL2 && shadowFBO && shadowProg);
    const lFwd = [-sunDir[0], -sunDir[1], -sunDir[2]];
    const lSide = cross(lFwd, Math.abs(lFwd[1]) > 0.999 ? [0, 0, -1] : [0, 1, 0]);
    const lUp = cross(lSide, lFwd);
    const lEye = [tx + sunDir[0] * 48, ty + sunDir[1] * 48, tz + sunDir[2] * 48];
    const lSpan = Math.max(12, Math.min(34, Math.hypot(tx - x, ty - y, tz - z) * 0.95));

    if (useShadow) {
      depthPass = true;
      active = null;
      activeUv = null;
      gl.bindFramebuffer(gl.FRAMEBUFFER, shadowFBO);
      gl.viewport(0, 0, SHADOW_SIZE, SHADOW_SIZE);
      gl.clear(gl.DEPTH_BUFFER_BIT);
      gl.useProgram(shadowProg);
      gl.disableVertexAttribArray(loc.normal);
      gl.disableVertexAttribArray(loc.tint);
      if (loc.uv >= 0) gl.disableVertexAttribArray(loc.uv);
      gl.uniform3fv(shLoc.lEye, lEye);
      gl.uniform3fv(shLoc.lSide, lSide);
      gl.uniform3fv(shLoc.lUp, lUp);
      gl.uniform3fv(shLoc.lFwd, lFwd);
      gl.uniform1f(shLoc.lSpan, lSpan);
      emitGeometry(commands, dt, true);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.enableVertexAttribArray(loc.normal);
      depthPass = false;
    }

    active = null;
    activeUv = null;
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.useProgram(program);
    if (loc.uLn) {
      const lp = new Float32Array(16), lc = new Float32Array(16), ld = new Float32Array(16);
      let ln = 0;
      let tmOn = 0, tmExp = 1;
      for (const c of commands) {
        if (c[0] === "pointLight" && ln < 4) {
          const col = rgb(c[4] || "#ffffff");
          lp.set([+c[1] || 0, +c[2] || 0, +c[3] || 0, Math.max(0.1, +c[6] || 14)], ln * 4);
          lc.set([col[0], col[1], col[2], Math.max(0, +c[5] || 1.4)], ln * 4);
          ld.set([0, -1, 0, 0], ln * 4);
          ln++;
        } else if (c[0] === "spotLight" && ln < 4) {
          const col = rgb(c[7] || "#ffffff");
          const dir = unit([+c[4] || 0, +c[5] || -1, +c[6] || 0]);
          const outerCos = Math.cos((Math.max(2, Math.min(89, +c[10] || 32)) * Math.PI) / 180);
          lp.set([+c[1] || 0, +c[2] || 0, +c[3] || 0, Math.max(0.1, +c[9] || 18)], ln * 4);
          lc.set([col[0], col[1], col[2], Math.max(0, +c[8] || 2.0)], ln * 4);
          ld.set([dir[0], dir[1], dir[2], outerCos], ln * 4);
          ln++;
        } else if (c[0] === "sky" && c[1] && typeof c[1] === "object") {
          if (String(c[1].tonemap || "").toLowerCase() === "aces") tmOn = 1;
          if (+c[1].exposure > 0.05) tmExp = +c[1].exposure;
        } else if (c[0] === "tonemap") {
          tmOn = String(c[1] || "").toLowerCase() === "aces" ? 1 : 0;
          if (+c[2] > 0.05) tmExp = +c[2];
        }
      }
      gl.uniform1i(loc.uLn, ln);
      if (loc.uLp) gl.uniform4fv(loc.uLp, lp);
      if (loc.uLc) gl.uniform4fv(loc.uLc, lc);
      if (loc.uLd) gl.uniform4fv(loc.uLd, ld);
      if (loc.uTm) gl.uniform2f(loc.uTm, tmOn, tmExp);
    }
    gl.uniform3fv(loc.forward, forward);
    gl.uniform3fv(loc.side, side);
    gl.uniform3fv(loc.up, cross(side, forward));
    gl.uniform1i(loc.ortho, ortho ? 1 : 0);
    gl.uniform3fv(loc.sun, sunDir);
    gl.uniform1f(loc.ambient, light[4]);
    gl.uniform3fv(loc.haze, rgb(light[5]));
    gl.uniform1f(loc.farFog, light[6]);
    if (useShadow) {
      gl.uniform3fv(loc.lEye, lEye);
      gl.uniform3fv(loc.lSide, lSide);
      gl.uniform3fv(loc.lUp, lUp);
      gl.uniform3fv(loc.lFwd, lFwd);
      gl.uniform1f(loc.lSpan, lSpan);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, shadowTex);
      gl.uniform1i(loc.shadowMap, 0);
    }
    const xrCmd = commands.findLast ? commands.findLast((c) => c[0] === "xr") : commands.filter((c) => c[0] === "xr").pop();
    const ipd = xrCmd ? Math.max(0, Math.min(0.3, Number(xrCmd[1]) || 0)) : 0;
    if (ipd > 0.001) {
      const hw = Math.max(1, (canvas.width / 2) | 0);
      gl.uniform2f(loc.lens, (lens * canvas.height) / hw, lens);
      for (const [vx, off, adv] of [[0, -ipd * 0.5, !useShadow], [hw, ipd * 0.5, false]]) {
        gl.viewport(vx, 0, hw, canvas.height);
        gl.uniform3f(loc.eye, x + side[0] * off, y + side[1] * off, z + side[2] * off);
        emitGeometry(commands, dt, adv);
      }
    } else {
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.uniform3f(loc.eye, x, y, z);
      gl.uniform2f(loc.lens, (lens * canvas.height) / canvas.width, lens);
      emitGeometry(commands, dt, !useShadow);
    }
  };
}
