// A small game must run without eval, HTTP, an IDE or a browser. Check the
// actual exported scripts, including the bridge and each host's tap events.
const fs = require("node:fs"),
  path = require("node:path"),
  assert = require("node:assert/strict"),
  vm = require("node:vm");
const folder = process.argv[2];
const read = (f) => fs.readFileSync(path.join(folder, f), "utf8");
const words = [],
  status = {},
  events = {};
const ctx = {
  setTransform() {},
  fillRect() {},
  fillText(s) {
    words.push(s);
  },
};
const canvas = {
  clientWidth: 360,
  clientHeight: 640,
  getContext: () => ctx,
  getBoundingClientRect: () => ({ left: 0, top: 0 }),
  setPointerCapture() {},
};
const window = { addEventListener() {} },
  document = { getElementById: (id) => (id === "play" ? canvas : status), addEventListener() {} };
const wx = {
  createCanvas: () => canvas,
  getWindowInfo: () => ({ windowWidth: 360, windowHeight: 640 }),
  onTouchStart(fn) {
    events.down = fn;
  },
  onTouchEnd(fn) {
    events.up = fn;
  },
  onTouchMove() {},
  onHide() {},
  onShow() {},
  showModal(e) {
    throw Error(e.content);
  },
};
let tick;
const world = vm.createContext(
  {
    window,
    document,
    wx,
    require: (id) => {
      assert.equal(id, "./runtime.js");
      return window.NovaRuntime;
    },
    requestAnimationFrame(fn) {
      tick = fn;
    },
  },
  { codeGeneration: { strings: false, wasm: false } }
);
for (const file of ["runtime.js", "game.js"]) vm.runInContext(read(file), world, { timeout: 1500 });
setImmediate(() => {
  assert.equal(typeof tick, "function", status.textContent);
  tick(10);
  assert.deepEqual(words, ["ready"]);
  const p = { identifier: 1, clientX: 99, clientY: 201, isPrimary: true };
  function tap() {
    if (events.down) {
      events.down({ changedTouches: [p] });
      events.up({ changedTouches: [p] });
    } else {
      canvas.onpointerdown(p);
      canvas.onpointerup(p);
    }
  }
  tap();
  tick(30);
  assert(words.includes("clicked"));
  words.length = 0;
  tap();
  tick(50);
  assert.deepEqual(words, ["ready"]);
});
