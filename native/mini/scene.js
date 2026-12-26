// Depth-tested layer between the backdrop and HUD. It uses the same logical
// focal length and axes as gfx.project in the game bridge.
function scene3D(canvas, decode) {
  const gl = canvas.getContext("webgl", { alpha: true, antialias: true, preserveDrawingBuffer: true });
  if (!gl) throw Error("设备未提供 WebGL，无法运行 3D 游戏");
  const program = gl.createProgram();
  function shader(type, source) {
    const sh = gl.createShader(type);
    gl.shaderSource(sh, source);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(sh));
    gl.attachShader(program, sh);
    gl.deleteShader(sh);
  }
  shader(
    gl.VERTEX_SHADER,
    `
    attribute vec3 pos,normal,tint;
    uniform mat4 root,part;
    uniform vec3 eye,side,up,forward,base;
    uniform vec2 lens;
    varying vec3 N,C;
    varying float Z;
    void main(){
      mat4 m=root*part;
      vec3 q=(m*vec4(pos,1.)).xyz-eye;
      float z=dot(q,forward);
      gl_Position=vec4(dot(q,side)*lens.x,dot(q,up)*lens.y,1.00004667*z-.07000163,z);
      mat3 a=mat3(m);
      N=normalize(mat3(cross(a[1],a[2]),cross(a[2],a[0]),cross(a[0],a[1]))*normal);
      C=base*tint;
      Z=z;
    }`
  );
  shader(
    gl.FRAGMENT_SHADER,
    `
    precision mediump float;
    uniform vec3 sun,haze;
    uniform float ambient,farFog;
    varying vec3 N,C;
    varying float Z;
    void main(){
      float d=max(0.,dot(normalize(N),normalize(sun)));
      vec3 c=C*(ambient+(1.1-ambient)*d);
      float f=farFog>0.?smoothstep(0.32*farFog,farFog,Z):0.;
      gl_FragColor=vec4(mix(c,haze,f),1.);
    }`
  );
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(program));
  gl.useProgram(program);
  gl.enable(gl.DEPTH_TEST);
  gl.depthFunc(gl.LEQUAL);
  const loc = {},
    shapes = new Map(),
    actors = new Map();
  for (const k of [
    "root",
    "part",
    "eye",
    "side",
    "up",
    "forward",
    "lens",
    "sun",
    "ambient",
    "haze",
    "farFog",
    "base",
  ])
    loc[k] = gl.getUniformLocation(program, k);
  for (const k of ["pos", "normal", "tint"]) {
    loc[k] = gl.getAttribLocation(program, k);
    gl.enableVertexAttribArray(loc[k]);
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
  function primitive(ball) {
    const a = [],
      idx = [];
    if (ball) {
      for (let j = 0; j <= 10; j++)
        for (let i = 0; i <= 16; i++) {
          const u = (i * Math.PI) / 8,
            v = (j * Math.PI) / 10,
            p = [Math.cos(u) * Math.sin(v), Math.cos(v), Math.sin(u) * Math.sin(v)];
          a.push(...p, ...p);
          const k = j * 17 + i;
          if (j < 10 && i < 16) idx.push(k, k + 1, k + 17, k + 17, k + 1, k + 18);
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
          idx.push(k, k + 1, k + 2, k + 2, k + 1, k + 3);
        }
    }
    return {
      v: buffer(gl.ARRAY_BUFFER, new Float32Array(a)),
      i: buffer(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(idx)),
      count: idx.length,
      type: gl.UNSIGNED_SHORT,
    };
  }
  const cube = primitive(false),
    ball = primitive(true);
  function mesh(id) {
    if (!shapes.has(id)) {
      const bytes = decode(data.shapes[id]),
        n = new DataView(bytes).getUint32(0, true),
        size = n > 65535 ? 4 : 2;
      if (size === 4 && !gl.getExtension("OES_element_index_uint")) throw Error("请精简模型网格");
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
  let active;
  function draw(shape, part, tone) {
    if (active !== shape) {
      active = shape;
      gl.bindBuffer(gl.ARRAY_BUFFER, shape.v);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, shape.i);
      const stride = shape.packed ? 20 : 24;
      gl.vertexAttribPointer(loc.pos, 3, gl.FLOAT, false, stride, 0);
      gl.vertexAttribPointer(loc.normal, 3, shape.packed ? gl.BYTE : gl.FLOAT, !!shape.packed, stride, 12);
      if (shape.packed) {
        gl.enableVertexAttribArray(loc.tint);
        gl.vertexAttribPointer(loc.tint, 3, gl.UNSIGNED_BYTE, true, 20, 15);
      } else {
        gl.disableVertexAttribArray(loc.tint);
        gl.vertexAttrib3f(loc.tint, 1, 1, 1);
      }
    }
    gl.uniformMatrix4fv(loc.part, false, part);
    gl.uniform3fv(loc.base, rgb(tone));
    gl.drawElements(gl.TRIANGLES, shape.count, shape.type, 0);
  }
  function actor(c, dt) {
    const [, id, x, y, z, yaw, height, run, weapon, fire, tone] = c;
    const size = Math.max(0.25, Math.min(8, height)) / 1.82;
    const a = actors.get(id) || { x, z, phase: 0 };
    const dx = x - a.x,
      dz = z - a.z;
    const speed = Math.min(
      12,
      Math.hypot(dx / dt - run * Math.sin(yaw), dz / dt - run * Math.cos(yaw)) / size
    );
    a.phase = (a.phase + dt * Math.min(3.1, 0.78 + speed * 0.25) * Math.min(1, speed / 1.25)) % 1;
    a.x = x;
    a.z = z;
    actors.set(id, a);
    const rig = data.rigs[weapon === "rifle" ? 1 : 0],
      pose = rig.poses[speed > 0.16 ? 1 + Math.floor(16 * a.phase) : 0];
    const lean = Math.max(-0.2, Math.min(0.2, (-dx / dt) * 0.025));
    gl.uniformMatrix4fv(loc.root, false, matrix(x, y, z, size, size, size, yaw, 0, lean));
    for (let i = 0; i < pose.length; i++) {
      const [round, color] = rig.parts[i],
        m = pose[i].map((v) => v / 10000);
      draw(
        round ? ball : cube,
        [...m.slice(0, 3), 0, ...m.slice(3, 6), 0, ...m.slice(6, 9), 0, ...m.slice(9), 1],
        color[0] === 0 && color[1] === 1 && color[2] === 0 ? tone : color
      );
    }
    if (weapon === "rifle" && fire) draw(ball, matrix(0.148, 1.38, -1.39, 0.07, 0.065, 0.17), "#ffbc37");
  }
  return function paint(commands, camera, dt) {
    const [, x, y, z, tx, ty, tz, fov] = camera;
    const forward = unit([tx - x, ty - y, tz - z]),
      side = cross(forward, Math.abs(forward[1]) > 0.999 ? [0, 0, -1] : [0, 1, 0]);
    const lens = 1 / Math.tan((Math.max(18, Math.min(110, fov)) * Math.PI) / 360);
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.uniform3f(loc.eye, x, y, z);
    gl.uniform3fv(loc.forward, forward);
    gl.uniform3fv(loc.side, side);
    gl.uniform3fv(loc.up, cross(side, forward));
    gl.uniform2f(loc.lens, (lens * canvas.height) / canvas.width, lens);
    const light = commands.find((c) => c[0] === "light") || ["light", -0.5, 0.9, 0.4, 0.44, "#8898b3", 0];
    gl.uniform3fv(loc.sun, light.slice(1, 4));
    gl.uniform1f(loc.ambient, light[4]);
    gl.uniform3fv(loc.haze, rgb(light[5]));
    gl.uniform1f(loc.farFog, light[6]);
    const live = new Set();
    gl.uniformMatrix4fv(loc.root, false, identity);
    for (const c of commands) {
      if (c[0] === "box") draw(cube, matrix(...c.slice(1, 7), ...c.slice(8)), c[7]);
      if (c[0] === "sphere") draw(ball, matrix(c[1], c[2], c[3], c[4], c[4], c[4]), c[5]);
      if (c[0] === "actor") {
        live.add(c[1]);
        actor(c, dt);
        gl.uniformMatrix4fv(loc.root, false, identity);
      }
      if (c[0] === "model") {
        const model = data.files[data.roles[c[1]]];
        if (!model || !model.mesh) continue;
        const k = c[5] / model.scale;
        gl.uniformMatrix4fv(loc.root, false, matrix(c[2], c[3], c[4], k, k, k, c[6], c[7], c[8]));
        for (const p of model.mesh.parts) draw(mesh(p[0]), p[1], p[3]);
        gl.uniformMatrix4fv(loc.root, false, identity);
      }
    }
    for (const id of actors.keys()) if (!live.has(id)) actors.delete(id);
  };
}
