const { metrics, samples, shotNo } = novaBench;
const img = Object.fromEntries(Object.keys(samples).map((k) => [k, "images/" + k + ".webp"]));
const $ = (id) => document.getElementById(id);
const games = {
  sonar: [
    "深海回声",
    "发射声呐，绕开狮子鱼，靠近发光的救援浮标。",
    "拖动或按方向键移动，轻点或按空格发射声呐",
  ],
  guard: ["轨道守卫", "在星轨之间躲避炮火，击落入侵的飞行器。", "左右移动，按住空格或拖动开启护盾"],
  mail: ["云端邮局", "驾驶邮机穿过云层，把信送到发光的小岛。", "方向键或拖动飞行"],
  tram: ["森林夜班车", "在三条林间轨道上切换，带迷路的小动物回家。", "左右键或轻点轨道换道"],
};
let current = "sonar",
  dim = "3D",
  index = 0,
  playing = false,
  values,
  key;
function format(n) {
  return n.toFixed(2);
}
function buttonState() {
  $("play").innerHTML = playing
    ? '<svg viewBox="0 0 16 16"><rect x="2" y="2" width="12" height="12" rx="2"/></svg>结束试玩'
    : '<svg viewBox="0 0 16 16"><path d="M3 1L15 8L3 15Z"/></svg>开始试玩';
  $("play").classList.toggle("stop", playing);
  $("shot").hidden = playing;
  $("game").hidden = !playing;
  $("again").hidden = !playing;
  $("state").textContent = playing ? "Web 试玩" : "桌面实拍 · 第 " + shotNo[current] + " 帧";
}
function run(value) {
  playing = value;
  buttonState();
  const f = $("game");
  if (!playing) {
    f.removeAttribute("src");
    return;
  }
  f.onload = () => {
    if (playing) f.focus();
  };
  f.src = "games/" + key + "/";
}
function display() {
  key = current + "-" + dim;
  $("open").href = "games/" + key + "/";
  const g = games[current],
    m = metrics[key];
  $("title").textContent = g[0];
  $("about").textContent = g[1];
  $("keys").textContent = g[2];
  $("shot").src = img[key];
  $("shot").alt = g[0] + " · " + dim + " 桌面原始帧";
  for (const b of $("dimensions").children) {
    b.setAttribute("aria-pressed", b.textContent === dim);
    b.onclick = () => select(current, b.textContent);
  }
  $("games").innerHTML = Object.keys(games)
    .map(
      (k) =>
        '<button class="thumb" data-id="' +
        k +
        '" aria-pressed="' +
        (k === current) +
        '"><img alt="" src="' +
        img[k + "-" + dim] +
        '"><div>' +
        games[k][0] +
        "</div></button>"
    )
    .join("");
  for (const b of $("games").children) b.onclick = () => select(b.dataset.id, dim);
  $("kpi").innerHTML = [
    ["帧耗时 P95", format(m.p95_ms), "ms"],
    ["平均帧耗时", format(m.avg_ms), "ms"],
    ["最慢一帧", format(m.slowest_ms), "ms"],
    ["超出 60 Hz 预算", m.miss60, "/ " + m.samples],
  ]
    .map((t) => "<div><small>" + t[0] + "</small><output>" + t[1] + "<i>" + t[2] + "</i></output></div>")
    .join("");
  $("info").innerHTML = [
    ["脚本与逻辑均值", format(m.update_ms) + " ms"],
    ["绘制与读回均值", format(m.draw_ms) + " ms"],
    ["进程内存峰值", m.peak_mib.toFixed(1) + " MiB"],
    ["平均 CPU", format(m.cpu_pct) + "%"],
  ]
    .map((r) => '<div class="flex spread"><span>' + r[0] + "</span><b>" + r[1] + "</b></div>")
    .join("");
  $("rows").innerHTML = Object.keys(games)
    .flatMap((k) =>
      ["2D", "3D"].map((d) => {
        const v = metrics[k + "-" + d];
        return (
          '<tr class="' +
          (k + "-" + d === key ? "chosen" : "") +
          '"><td><button data-name="' +
          k +
          '" data-dim="' +
          d +
          '">' +
          games[k][0] +
          " · " +
          d +
          "</button></td>" +
          [v.avg_ms, v.p95_ms, v.p99_ms, v.slowest_ms]
            .map((x) => "<td>" + format(x) + " ms</td>")
            .join("") +
          "<td>" +
          v.miss60 +
          " / " +
          v.samples +
          "</td><td>" +
          v.peak_mib.toFixed(1) +
          " MiB</td></tr>"
        );
      })
    )
    .join("");
  for (const b of $("rows").querySelectorAll("button"))
    b.onclick = () => {
      select(b.dataset.name, b.dataset.dim);
      window.scrollTo(0, 0);
    };
  buttonState();
  plot();
}
function select(id, d) {
  if (id === current && d === dim) return;
  dim = d;
  current = id;
  display();
  if (playing) run(true);
}
function point(i) {
  const x = 30 + (i / 269) * 324;
  $("spot").setAttribute("cx", x);
  $("spot").setAttribute("cy", 158 - (7 * values[i]) / 1000);
  $("cursor").setAttribute("x1", x);
  $("cursor").setAttribute("x2", x);
  $("point").textContent =
    "第 " +
    (60 + i) +
    " 帧　·　" +
    (values[i] / 1000).toFixed(3) +
    " ms　·　本轮 " +
    values.length +
    " 帧";
}
function plot() {
  values = samples[key][index];
  const y = (v) => 158 - 7 * v;
  const trace = values
    .map((v, i) => (30 + (i / 269) * 324).toFixed(2) + "," + y(v / 1000).toFixed(2))
    .join(" ");
  let g = [0, 5, 10, 15, 20]
    .map(
      (v) =>
        '<text y="' +
        (y(v) + 4) +
        '" x="2">' +
        v +
        '</text><line stroke="#28384c" x1="30" x2="354" y1="' +
        y(v) +
        '" y2="' +
        y(v) +
        '"/>'
    )
    .join("");
  g +=
    '<path fill="#58dfc115" d="M30 158 L' +
    trace +
    ' L354 158Z"/><polyline fill="none" stroke="#74e4d7" stroke-width="1.5" stroke-linejoin="round" points="' +
    trace +
    '"/>';
  g +=
    '<line x1="30" y1="41.3" x2="354" y2="41.3" stroke="#efc17f" stroke-dasharray="5 4"/><text x="300" y="35" style="fill:#efc17f">60 Hz</text><line id="cursor" y1="17" y2="158" stroke="#d5ebf9" opacity=".58"/><circle id="spot" r="3.5" fill="#83f5d9" stroke="#0b1421"/>';
  g += [60, 120, 180, 240, 300]
    .map(
      (v) =>
        '<text x="' + (30 + (324 * (v - 60)) / 269) + '" y="177" text-anchor="middle">' + v + "</text>"
    )
    .join("");
  $("chart").innerHTML = g;
  point(values.indexOf(Math.max(...values)));
}
$("chart").onpointermove = (e) => {
  const svg = $("chart");
  const pt = svg.createSVGPoint();
  pt.x = e.clientX;
  pt.y = e.clientY;
  const x = pt.matrixTransform(svg.getScreenCTM().inverse()).x;
  point(Math.max(0, Math.min(269, Math.round(((x - 30) * 269) / 324))));
};
$("round").onchange = (e) => {
  index = Number(e.target.value);
  plot();
};
$("play").onclick = () => run(!playing);
$("again").onclick = () => run(true);
$("aggregate").textContent =
  "每个场景统计 1,080 帧。合计 P95 为 " +
  format(metrics.ALL.p95_ms) +
  " 毫秒，最慢一帧 " +
  format(metrics.ALL.slowest_ms) +
  " 毫秒，超过 60 Hz 单帧预算的有 " +
  metrics.ALL.miss60 +
  " 帧。";
display();
