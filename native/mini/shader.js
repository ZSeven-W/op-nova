// Zero-eval safe fragment shader expression evaluator for Web & WeChat Mini Games.
// Matches Rust src/shader_dsl.rs AST, builtins, and safety limits.
function novaShaders(makeCanvas) {
  const lib = new Map();
  const ALLOWED_VARS = new Set(["u","v","x","y","t","w","h","pi","tau","u0","u1","u2","u3","u4","u5","u6","u7"]);
  const ARITY = { sin:1, cos:1, tan:1, abs:1, sqrt:1, floor:1, fract:1, exp:1, sat:1, min:2, max:2, pow:2, step:2, atan2:2, length:2, hash:2, clamp:3, mix:3, smoothstep:3, rgb:3, hsv:3, rgba:4 };

  function compile(src) {
    if (typeof src !== "string" || !src.trim() || src.length > 2048) return null;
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
    const bump = () => { if (++nodes > 128) throw Error("AST limit"); };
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
      else if (f === "hash") { const s = Math.sin(ev(a[0], e) * 127.1 + ev(a[1], e) * 311.7) * 43758.5453; v = s - Math.floor(s); }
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
      const ast = compile(expr);
      if (!ast) return false;
      lib.set(name, ast);
      return true;
    },
    draw(ctx, name, x, y, w, h, opts = {}) {
      const ast = lib.get(name);
      if (!ast || !(w > 0 && h > 0)) return;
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
