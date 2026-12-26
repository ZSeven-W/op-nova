// Exercise both render paths in a real browser. No platform accounts or network.
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const { chromium } = require("playwright-core");
const chrome =
  process.env.CHROME_BIN ||
  (process.platform === "darwin"
    ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
    : "/usr/bin/google-chrome");

(async () => {
  const browser = await chromium.launch({
    executablePath: chrome,
    headless: true,
    args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--disable-background-networking"],
  });
  try {
    const tab = await browser.newPage();
    await tab.addScriptTag({ path: path.join(__dirname, "../native/mini/scene.js") });
    const results = await tab.evaluate(() => {
      const size = 192;
      const identity = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
      // One visible triangle needs index 65536. The WebGL 2 host deliberately
      // does not advertise the WebGL 1 element-index extension.
      const n = 65537;
      const bytes = new ArrayBuffer(4 + n * 20 + 12);
      new DataView(bytes).setUint32(0, n, true);
      for (const [i, x, y] of [
        [0, -1, -1],
        [1, 1, -1],
        [65536, 0, 1],
      ]) {
        new Float32Array(bytes, 4 + i * 20, 3).set([x, y, 0]);
        new Uint8Array(bytes, 4 + i * 20 + 12, 6).set([0, 0, 127, 255, 255, 255]);
      }
      new Uint32Array(bytes, 4 + n * 20).set([0, 1, 65536]);
      window.data = {
        files: [{ scale: 1, mesh: { parts: [[0, identity, identity, [1, 0, 0]]] } }],
        roles: { big: 0 },
        shapes: [bytes],
      };
      function test(mode) {
        const canvas = document.createElement("canvas");
        canvas.width = canvas.height = size;
        const gl2 = mode === "webgl2" || mode === "noDepth";
        const gl = canvas.getContext(gl2 ? "webgl2" : "webgl", {
          preserveDrawingBuffer: true,
          alpha: true,
          antialias: true,
        });
        if (!gl) throw Error("No context for " + mode);
        const extension = gl.getExtension.bind(gl);
        let queries = 0;
        gl.getExtension = (name) => {
          if (name === "OES_element_index_uint") {
            queries++;
            if (gl2) return null;
          }
          return extension(name);
        };
        if (mode === "noDepth") gl.checkFramebufferStatus = () => gl.FRAMEBUFFER_UNSUPPORTED;
        const surface = {
          width: size,
          height: size,
          getContext(type) {
            if (type === "webgl2" && mode === "throws") throw Error("unsupported context");
            return type === (gl2 ? "webgl2" : "webgl") ? gl : null;
          },
        };
        const render = scene3D(surface, (x) => x);
        const eye = ["camera", 0, 0, 4, 0, 0, 0, 50];
        const sun = ["light", 0.7, 1, 0.6, 0.25, "#000000", 0];
        function paint(commands, camera = eye) {
          render([camera, sun, ...commands], camera, 1 / 60);
          const rgba = new Uint8Array(size * size * 4);
          gl.readPixels(0, 0, size, size, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
          if (gl.getError() !== gl.NO_ERROR) throw Error(mode + " GL error");
          return rgba;
        }
        const center = ((size / 2) * size + size / 2) * 4;
        const band = ["ring3d", 0, 0, 0, 1, 0.7, "#22ff55", 0, 0, 0];
        const side = paint([band])[center + 3];
        const hole = paint([band], ["camera", 0, 4, 0, 0, 0, 0, 50])[center + 3];
        const big = paint([["model", "big", 0, 0, 0, 1, 0, 0, 0]])[center];
        const floor = paint(
          [
            ["box", 0, -0.1, 0, 10, 0.2, 10, "#e4e4e4", 0, 0, 0],
            ["cone", 1, 1, 0, 0.65, 2, "#ff6020", 0, 0, 0],
            ["cylinder", -1, 1, 0, 0.55, 2, "#1177ff", 0, 0, 0],
          ],
          ["camera", 0, 7, 7, 0, 0, 0, 45]
        );
        // Count only neutral grey pixels on the receiver, excluding the colored solids.
        let dark = 0;
        for (let i = 0; i < floor.length; i += 4)
          if (
            floor[i + 3] === 255 &&
            floor[i] === floor[i + 1] &&
            floor[i] === floor[i + 2] &&
            floor[i] > 20 &&
            floor[i] < 155
          )
            dark++;
        gl.getExtension("WEBGL_lose_context")?.loseContext();
        return { mode, queries, big, side, hole, dark };
      }
      return ["webgl2", "webgl", "noDepth", "throws"].map(test);
    });
    for (const row of results) {
      const gl2 = row.mode === "webgl2" || row.mode === "noDepth";
      assert.equal(row.queries, gl2 ? 0 : 1, row.mode);
      assert(row.big > 50 && row.side === 255 && row.hole === 0, JSON.stringify(row));
      assert(row.mode === "webgl2" ? row.dark > 20 : row.dark === 0, JSON.stringify(row));
    }
    console.log("Mini renderer", results);
  } finally {
    await browser.close();
  }
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
