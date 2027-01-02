// Hardware WebGL2 + zero-eval JS fallback fragment shader engine for Web & WeChat.
// Supports both portable expression DSL (`define`) and multi-statement SkSL/GLSL (`defineCode`).
function novaShaders(makeCanvas) {
  const lib = new Map();
  const ALLOWED_VARS = new Set(["u","v","x","y","t","w","h","pi","tau","u0","u1","u2","u3","u4","u5","u6","u7"]);
  const ARITY = {
    sin:1, cos:1, tan:1, abs:1, sqrt:1, floor:1, fract:1, exp:1, sat:1,
    min:2, max:2, pow:2, step:2, atan2:2, length:2, hash:2, mod:2, noise:2, fbm:2,
    clamp:3, mix:3, smoothstep:3, rgb:3, hsv:3, sdCircle:3, rgba:4, sdBox:4
  };
  const HELPER_GLSL =
    "float nova_hash(float a,float b){return fract(sin(a*127.1+b*311.7)*43758.5453);}\n" +
    "float nova_noise(float x,float y){float ix=floor(x),iy=floor(y),fx=x-ix,fy=y-iy,ux=fx*fx*(3.-2.*fx),uy=fy*fy*(3.-2.*fy);return mix(mix(nova_hash(ix,iy),nova_hash(ix+1.,iy),ux),mix(nova_hash(ix,iy+1.),nova_hash(ix+1.,iy+1.),ux),uy);}\n" +
    "float nova_fbm(float x,float y){float v=0.,a=.5,px=x,py=y;for(int i=0;i<4;i++){v+=a*nova_noise(px,py);px*=2.03;py*=2.03;a*=.5;}return v;}\n" +
    "float nova_sd_circle(float x,float y,float r){return length(vec2(x,y))-r;}\n" +
    "float nova_sd_box(float x,float y,float bx,float by){vec2 q=abs(vec2(x,y))-vec2(bx,by);return length(max(q,vec2(0.)))+min(max(q.x,q.y),0.);}\n" +
    "vec3 nova_hsv(float H,float S,float V){vec3 p=abs(fract(vec3(H)+vec3(0.,2./3.,1./3.))*6.-3.);return V*mix(vec3(1.),clamp(p-1.,0.,1.),S);}\n" +
    "float saturate(float x){return clamp(x,0.,1.);}vec2 saturate(vec2 x){return clamp(x,0.,1.);}vec3 saturate(vec3 x){return clamp(x,0.,1.);}vec4 saturate(vec4 x){return clamp(x,0.,1.);}\n";

  function compileExpr(src) {
    if (typeof src !== "string" || !src.trim() || src.length > 4096) return null;
    const toks = [];
    for (let i = 0; i < src.length;) {
      const c = src[i];
      if (/\s/.test(c)) { i++; continue; }
      if ("+-*/(),".includes(c)) { toks.push({ k: c }); i++; continue; }
      if (/[0-9.]/.test(c)) {
        let j = i + 1, dot = c === ".";
        while (j < src.length && (/[0-9]/.test(src[j]) || (!dot && src[j] === "."))) { if (src[j] === ".") dot = true; j++; }
        const n = Number(src.slice(i, j));
        if (!Number.isFinite(n)) return null;
        toks.push({ k: "num", v: n }); i = j; continue;
      }
      if (/[A-Za-z_]/.test(c)) {
        let j = i + 1;
        while (j < src.length && /[A-Za-z0-9_]/.test(src[j])) j++;
        toks.push({ k: "id", v: src.slice(i, j) }); i = j; continue;
      }
      return null;
    }
    let pos = 0, nodes = 0;
    const bump = () => { if (++nodes > 160) throw Error("AST limit"); };
    const expr = (d) => {
      if (d > 20) throw Error("depth");
      let l = term(d + 1);
      while (toks[pos] && (toks[pos].k === "+" || toks[pos].k === "-")) { const op = toks[pos++].k; bump(); l = { k: "bin", op, l, r: term(d + 1) }; }
      return l;
    };
    const term = (d) => {
      let l = unary(d + 1);
      while (toks[pos] && (toks[pos].k === "*" || toks[pos].k === "/")) { const op = toks[pos++].k; bump(); l = { k: "bin", op, l, r: unary(d + 1) }; }
      return l;
    };
    const unary = (d) => {
      if (toks[pos] && toks[pos].k === "-") { pos++; bump(); return { k: "neg", a: unary(d + 1) }; }
      if (toks[pos] && toks[pos].k === "+") { pos++; return unary(d + 1); }
      return primary(d + 1);
    };
    const primary = (d) => {
      const tk = toks[pos];
      if (!tk) throw Error("eof");
      if (tk.k === "num") { pos++; bump(); return tk; }
      if (tk.k === "(") { pos++; const e = expr(d + 1); if (!toks[pos] || toks[pos].k !== ")") throw Error(")"); pos++; return e; }
      if (tk.k === "id") {
        pos++;
        if (toks[pos] && toks[pos].k === "(") {
          const ar = ARITY[tk.v]; if (!ar) throw Error("fn");
          pos++;
          const args = [];
          if (toks[pos] && toks[pos].k !== ")") {
            for (;;) { args.push(expr(d + 1)); if (toks[pos] && toks[pos].k === ",") pos++; else break; }
          }
          if (!toks[pos] || toks[pos].k !== ")" || args.length !== ar) throw Error("arity");
          pos++; bump();
          return { k: "call", f: tk.v, args };
        }
        if (!ALLOWED_VARS.has(tk.v)) throw Error("var");
        bump();
        return { k: "var", v: tk.v };
      }
      throw Error("tok");
    };
    try {
      const ast = expr(0);
      if (pos !== toks.length) return null;
      return ast;
    } catch { return null; }
  }

  function emitScalarGlsl(n) {
    if (n.k === "num") return Number(n.v).toFixed(6);
    if (n.k === "var") return n.v === "pi" ? "3.14159265" : n.v === "tau" ? "6.28318530" : n.v;
    if (n.k === "neg") return `(-(${emitScalarGlsl(n.a)}))`;
    if (n.k === "bin") return n.op === "/" ? `((${emitScalarGlsl(n.l)})/max(abs(${emitScalarGlsl(n.r)}),1e-5))` : `((${emitScalarGlsl(n.l)})${n.op}(${emitScalarGlsl(n.r)}))`;
    const a = n.args.map(emitScalarGlsl), f = n.f;
    if (f === "sat") return `clamp(${a[0]},0.,1.)`;
    if (f === "atan2") return `atan(${a[0]},${a[1]})`;
    if (f === "length") return `length(vec2(${a[0]},${a[1]}))`;
    if (f === "hash") return `nova_hash(${a[0]},${a[1]})`;
    if (f === "noise") return `nova_noise(${a[0]},${a[1]})`;
    if (f === "fbm") return `nova_fbm(${a[0]},${a[1]})`;
    if (f === "sdCircle") return `nova_sd_circle(${a[0]},${a[1]},${a[2]})`;
    if (f === "sdBox") return `nova_sd_box(${a[0]},${a[1]},${a[2]},${a[3]})`;
    if (f === "mod") return `mod(${a[0]},max(abs(${a[1]}),1e-5))`;
    if (f === "sqrt") return `sqrt(max(${a[0]},0.))`;
    if (f === "pow") return `pow(max(${a[0]},1e-5),${a[1]})`;
    return `${f}(${a.join(",")})`;
  }

  function exprToGlsl300(ast) {
    let body;
    if (ast.k === "call" && ast.f === "rgba") body = `vec4(${ast.args.map(emitScalarGlsl).join(",")})`;
    else if (ast.k === "call" && ast.f === "rgb") body = `vec4(${ast.args.map(emitScalarGlsl).join(",")},1.)`;
    else if (ast.k === "call" && ast.f === "hsv") body = `vec4(nova_hsv(${ast.args.map(emitScalarGlsl).join(",")}),1.)`;
    else body = `vec4(vec3(${emitScalarGlsl(ast)}),1.)`;
    return `#version 300 es\nprecision highp float;\nuniform vec2 u_res;uniform float u_time,u0,u1,u2,u3,u4,u5,u6,u7;\nin vec2 vUv;out vec4 fragColor;\n${HELPER_GLSL}void main(){float w=max(u_res.x,1.),h=max(u_res.y,1.),u=vUv.x,v=vUv.y,x=u*2.-1.,y=v*2.-1.,t=u_time;fragColor=clamp(${body},0.,1.);}`;
  }

  function codeToGlsl300(src) {
    if (typeof src !== "string" || !src.trim() || src.length > 16384) return null;
    if (/\b(while|goto|discard)\b|@compute|for\s*\([^;]*;\s*;/i.test(src)) return null;
    if (!/main\s*\(/.test(src)) return null;
    let body = src
      .replace(/\bhalf4\b/g, "vec4").replace(/\bhalf3\b/g, "vec3").replace(/\bhalf2\b/g, "vec2").replace(/\bhalf\b/g, "float")
      .replace(/\bfloat4\b/g, "vec4").replace(/\bfloat3\b/g, "vec3").replace(/\bfloat2\b/g, "vec2");
    body = body.replace(/vec4\s+main\s*\(\s*vec2\s+([A-Za-z_][A-Za-z0-9_]*)\s*\)/, "vec4 nova_user_main(vec2 $1)");
    if (!body.includes("nova_user_main")) return null;
    const hasRes = /\buniform\s+vec2\s+u_res\b/.test(body);
    const hasTime = /\buniform\s+float\s+u_time\b/.test(body);
    return `#version 300 es\nprecision highp float;\nin vec2 vUv;out vec4 fragColor;\n${hasRes ? "" : "uniform vec2 u_res;\n"}${hasTime ? "" : "uniform float u_time;\n"}${HELPER_GLSL}${body}\nvoid main(){fragColor=clamp(nova_user_main(vUv*max(u_res,vec2(1.))),0.,1.);}`;
  }

  // Lazy shared WebGL2 GPU shader renderer (falls back to pure JS tile if unavailable).
  let glCanvas = null, gl = null, glQuad = null;
  function ensureGl() {
    if (gl !== null) return gl;
    try {
      glCanvas = makeCanvas();
      gl = glCanvas.getContext && glCanvas.getContext("webgl2", { premultipliedAlpha: false, preserveDrawingBuffer: true });
      if (!gl) { gl = false; return false; }
      glQuad = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, glQuad);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1,-1, 1,-1, -1,1, 1,1]), gl.STATIC_DRAW);
      return gl;
    } catch { gl = false; return false; }
  }
  function compileGlProgram(fragSrc) {
    const g = ensureGl();
    if (!g) return null;
    const vsSrc = "#version 300 es\nin vec2 aPos;out vec2 vUv;void main(){vUv=vec2(aPos.x*.5+.5,.5-aPos.y*.5);gl_Position=vec4(aPos,0.,1.);}";
    const mk = (type, s) => {
      const sh = g.createShader(type);
      g.shaderSource(sh, s); g.compileShader(sh);
      if (!g.getShaderParameter(sh, g.COMPILE_STATUS)) { g.deleteShader(sh); return null; }
      return sh;
    };
    const vs = mk(g.VERTEX_SHADER, vsSrc), fs = mk(g.FRAGMENT_SHADER, fragSrc);
    if (!vs || !fs) return null;
    const prog = g.createProgram();
    g.attachShader(prog, vs); g.attachShader(prog, fs); g.linkProgram(prog);
    g.deleteShader(vs); g.deleteShader(fs);
    if (!g.getProgramParameter(prog, g.LINK_STATUS)) { g.deleteProgram(prog); return null; }
    return prog;
  }

  const hash2 = (a, b) => { const s = Math.sin(a * 127.1 + b * 311.7) * 43758.5453; return s - Math.floor(s); };
  const noise2 = (x, y) => {
    const ix = Math.floor(x), iy = Math.floor(y), fx = x - ix, fy = y - iy;
    const ux = fx * fx * (3 - 2 * fx), uy = fy * fy * (3 - 2 * fy);
    const a = hash2(ix, iy), b = hash2(ix + 1, iy), c = hash2(ix, iy + 1), d = hash2(ix + 1, iy + 1);
    return (a + (b - a) * ux) * (1 - uy) + (c + (d - c) * ux) * uy;
  };
  const fbm2 = (x, y) => { let v = 0, a = 0.5; for (let i = 0; i < 4; i++) { v += a * noise2(x, y); x *= 2.03; y *= 2.03; a *= 0.5; } return v; };

  function ev(n, e) {
    let v = 0;
    if (n.k === "num") v = n.v;
    else if (n.k === "var") v = e[n.v] ?? 0;
    else if (n.k === "neg") v = -ev(n.a, e);
    else if (n.k === "bin") {
      const l = ev(n.l, e), r = ev(n.r, e);
      v = n.op === "+" ? l + r : n.op === "-" ? l - r : n.op === "*" ? l * r : l / (Math.abs(r) < 1e-5 ? 1e-5 : r);
    } else if (n.k === "call") {
      const a = n.args, f = n.f;
      if (f === "sin") v = Math.sin(ev(a[0], e));
      else if (f === "cos") v = Math.cos(ev(a[0], e));
      else if (f === "tan") v = Math.max(-1e4, Math.min(1e4, Math.tan(ev(a[0], e))));
      else if (f === "abs") v = Math.abs(ev(a[0], e));
      else if (f === "sqrt") v = Math.sqrt(Math.max(0, ev(a[0], e)));
      else if (f === "floor") v = Math.floor(ev(a[0], e));
      else if (f === "fract") { const x = ev(a[0], e); v = x - Math.floor(x); }
      else if (f === "exp") v = Math.exp(Math.max(-20, Math.min(20, ev(a[0], e))));
      else if (f === "sat") v = Math.max(0, Math.min(1, ev(a[0], e)));
      else if (f === "min") v = Math.min(ev(a[0], e), ev(a[1], e));
      else if (f === "max") v = Math.max(ev(a[0], e), ev(a[1], e));
      else if (f === "pow") v = Math.pow(Math.max(1e-5, ev(a[0], e)), Math.max(-16, Math.min(16, ev(a[1], e))));
      else if (f === "step") v = ev(a[1], e) < ev(a[0], e) ? 0 : 1;
      else if (f === "atan2") v = Math.atan2(ev(a[0], e), ev(a[1], e));
      else if (f === "length") v = Math.hypot(ev(a[0], e), ev(a[1], e));
      else if (f === "hash") v = hash2(ev(a[0], e), ev(a[1], e));
      else if (f === "noise") v = noise2(ev(a[0], e), ev(a[1], e));
      else if (f === "fbm") v = fbm2(ev(a[0], e), ev(a[1], e));
      else if (f === "mod") { const b = Math.max(1e-5, Math.abs(ev(a[1], e))); const x = ev(a[0], e); v = ((x % b) + b) % b; }
      else if (f === "sdCircle") v = Math.hypot(ev(a[0], e), ev(a[1], e)) - ev(a[2], e);
      else if (f === "sdBox") { const qx = Math.abs(ev(a[0], e)) - ev(a[2], e), qy = Math.abs(ev(a[1], e)) - ev(a[3], e); v = Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0); }
      else if (f === "clamp") { const lo = ev(a[1], e), hi = ev(a[2], e); v = Math.max(Math.min(lo, hi), Math.min(Math.max(lo, hi), ev(a[0], e))); }
      else if (f === "mix") { const x0 = ev(a[0], e); v = x0 + (ev(a[1], e) - x0) * ev(a[2], e); }
      else if (f === "smoothstep") { const e0 = ev(a[0], e), e1 = ev(a[1], e), u = Math.max(0, Math.min(1, (ev(a[2], e) - e0) / Math.max(1e-5, Math.abs(e1 - e0)))); v = u * u * (3 - 2 * u); }
    }
    return Number.isFinite(v) ? v : 0;
  }

  function hsv(h, s, v) {
    const f = (k) => { const p = Math.abs((((h + k) % 1 + 1) % 1) * 6 - 3); return v * (1 + (Math.max(0, Math.min(1, p - 1)) - 1) * Math.max(0, Math.min(1, s))); };
    return [f(0), f(2 / 3), f(1 / 3), 1];
  }

  let tile = null, tctx = null;
  return {
    define(name, expr) {
      if (typeof name !== "string" || !name || name.length > 32) return false;
      const ast = compileExpr(expr);
      if (!ast) return false;
      lib.set(name, { ast, glsl: exprToGlsl300(ast), prog: undefined });
      return true;
    },
    defineCode(name, code) {
      if (typeof name !== "string" || !name || name.length > 32) return false;
      const glsl = codeToGlsl300(code);
      if (!glsl) return false;
      lib.set(name, { ast: null, glsl, prog: undefined });
      return true;
    },
    draw(ctx, name, x, y, w, h, opts = {}) {
      const entry = lib.get(name);
      if (!entry || !(w > 0 && h > 0)) return;
      if (entry.prog === undefined && entry.glsl) entry.prog = compileGlProgram(entry.glsl);
      if (entry.prog && gl) {
        const gw = Math.max(16, Math.min(512, Math.round(w))), gh = Math.max(16, Math.min(512, Math.round(h)));
        if (glCanvas.width !== gw || glCanvas.height !== gh) { glCanvas.width = gw; glCanvas.height = gh; }
        gl.viewport(0, 0, gw, gh);
        gl.useProgram(entry.prog);
        const set1 = (k, val) => { const loc = gl.getUniformLocation(entry.prog, k); if (loc) gl.uniform1f(loc, Number(val) || 0); };
        const rloc = gl.getUniformLocation(entry.prog, "u_res");
        if (rloc) gl.uniform2f(rloc, gw, gh);
        set1("u_time", opts.t ?? opts.u_time ?? 0);
        for (let i = 0; i < 8; i++) set1("u" + i, opts["u" + i] ?? 0);
        for (const [k, val] of Object.entries(opts)) {
          if (k === "t" || k === "res" || k === "radius" || k === "opacity") continue;
          const loc = gl.getUniformLocation(entry.prog, k);
          if (!loc) continue;
          if (typeof val === "number") gl.uniform1f(loc, val);
          else if (Array.isArray(val)) {
            if (val.length === 2) gl.uniform2f(loc, val[0], val[1]);
            else if (val.length === 3) gl.uniform3f(loc, val[0], val[1], val[2]);
            else if (val.length >= 4) gl.uniform4f(loc, val[0], val[1], val[2], val[3]);
          }
        }
        gl.bindBuffer(gl.ARRAY_BUFFER, glQuad);
        const posLoc = gl.getAttribLocation(entry.prog, "aPos");
        gl.enableVertexAttribArray(posLoc);
        gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 0, 0);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        ctx.drawImage(glCanvas, x, y, w, h);
        return;
      }
      if (!entry.ast) return;
      const ast = entry.ast;
      const res = Math.max(16, Math.min(128, (opts.res | 0) || 64));
      if (!tile) { tile = makeCanvas(); tctx = tile.getContext("2d"); }
      if (!tctx || !tctx.createImageData) return;
      if (tile.width !== res || tile.height !== res) { tile.width = tile.height = res; }
      const img = tctx.createImageData(res, res), d = img.data;
      const env = { u: 0, v: 0, x: 0, y: 0, t: Number(opts.t) || 0, w: res, h: res, pi: Math.PI, tau: Math.PI * 2, u0: +opts.u0 || 0, u1: +opts.u1 || 0, u2: +opts.u2 || 0, u3: +opts.u3 || 0, u4: +opts.u4 || 0, u5: +opts.u5 || 0, u6: +opts.u6 || 0, u7: +opts.u7 || 0 };
      for (let py = 0; py < res; py++) {
        env.v = (py + 0.5) / res; env.y = env.v * 2 - 1;
        for (let px = 0; px < res; px++) {
          env.u = (px + 0.5) / res; env.x = env.u * 2 - 1;
          let col;
          if (ast.k === "call" && ast.f === "rgba") col = ast.args.map((a) => ev(a, env));
          else if (ast.k === "call" && ast.f === "rgb") col = [ev(ast.args[0], env), ev(ast.args[1], env), ev(ast.args[2], env), 1];
          else if (ast.k === "call" && ast.f === "hsv") col = hsv(ev(ast.args[0], env), ev(ast.args[1], env), ev(ast.args[2], env));
          else { const g = ev(ast, env); col = [g, g, g, 1]; }
          const i = (py * res + px) * 4;
          d[i] = Math.round(Math.max(0, Math.min(1, col[0])) * 255);
          d[i + 1] = Math.round(Math.max(0, Math.min(1, col[1])) * 255);
          d[i + 2] = Math.round(Math.max(0, Math.min(1, col[2])) * 255);
          d[i + 3] = Math.round(Math.max(0, Math.min(1, col[3])) * 255);
        }
      }
      tctx.putImageData(img, 0, 0);
      ctx.drawImage(tile, x, y, w, h);
    },
  };
}
