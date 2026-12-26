// Data-only projects use the shared battle rules or the authored scene/map.
function level(data, runtime, W, H) {
  const spec = data.board,
    game = data.rules && runtime.game(data);
  const tiles = spec && spec.map ? spec.map.join("") : "";
  let scene = 0,
    at = tiles.indexOf("@"),
    items = new Set(),
    carrying = false,
    moves = 0;
  const history = [];
  for (let n = 0; n < tiles.length; n++) if (tiles[n] === "*") items.add(n);
  return function (dt, keys) {
    const k = JSON.parse(keys),
      cmd = [],
      cx = W / 2;
    let outcome = null;
    const line = (s, x, y, z = 28, c = "#f0f5ff") => cmd.push(["text", s, x, y, z, c, "center"]);
    const card = (x, y, w, h, s, enabled = true) => {
      cmd.push(["rect", x, y, w, h, enabled ? "#30385b" : "#24283b", 16]);
      line(
        s,
        x + w / 2,
        y + h / 2,
        Math.min(28, (w - 22) / Math.max(1, s.length)),
        enabled ? "#ffffff" : "#86899b"
      );
      return enabled && k.click && k.mx >= x && k.mx < x + w && k.my >= y && k.my < y + h;
    };
    cmd.push(["gradient", 0, 0, W, H, "#182144", "#070c18", 90, 0]);
    if (game) {
      const s = game.view();
      cmd.push(["image", s.sky, cx, 475, W, 920, 0], ["rect", 0, 0, W, 170, "#0e1425db", 0]);
      line(data.title, cx, 42, 30);
      line("第 " + s.wave + " 波    回合 " + s.turn + "    能量 " + s.energy + " / 5", cx, 804, 25);
      for (let i = 0; i < 2; i++) {
        const x = i ? 535 : 185;
        line(i ? s.enemyName : s.hero, x, 95, 25);
        line(
          i ? s.enemy + " / " + s.maxEnemy : s.hp + " / " + s.maxHp,
          x,
          135,
          24,
          i ? "#ff849e" : "#79eced"
        );
        cmd.push(["image", s.units[i], x, 460, 338, 338, i ? -0.75 : 0.75]);
      }
      line(s.report, cx, 748, 22);
      for (const a of s.cards) {
        if (
          card(
            42,
            868 + a.id * 112,
            636,
            94,
            a.name + "   " + a.compact + "   能量 " + a.energy,
            !a.locked
          ) ||
          k.hit[a.id + 1]
        ) {
          const after = game.play(a.id);
          if (after.outcome) outcome = [after.outcome > 0, after.report];
        }
      }
    } else if (spec.kind === "story") {
      const s = spec.scenes[scene];
      line(s.title, cx, 152, 36);
      const chars = Array.from(s.text);
      for (let j = 0; j < chars.length; j += 21)
        line(chars.slice(j, j + 21).join(""), cx, 255 + 44 * (j / 21), 27);
      s.choices.forEach((choice, i) => {
        if (card(38, 696 + i * 122, 644, 100, choice.label) || k.hit[i + 1]) scene = choice.to;
      });
      if (!s.choices.length) outcome = [s.win, s.title];
    } else {
      const w = spec.map[0].length,
        h = spec.map.length,
        r = Math.min(650 / w, 620 / h);
      line(data.title, cx, 90, 36);
      line(spec.hero + "   " + moves + " / " + spec.limit, cx, 158);
      line(
        spec.mode === "push"
          ? "把" + spec.item + "推到目标点"
          : (carrying ? "携带" + spec.item : "剩余 " + items.size + " 个" + spec.item) + "   →   出口",
        cx,
        223,
        24
      );
      for (let i = 0; i < tiles.length; i++) {
        const x = cx + ((i % w) - w / 2 + 0.5) * r,
          y = 563 + (Math.floor(i / w) - h / 2 + 0.5) * r;
        cmd.push([
          "rect",
          x - r / 2 + 1,
          y - r / 2 + 1,
          r - 2,
          r - 2,
          tiles[i] === "#" ? "#4a537e" : "#1e253b",
          5,
        ]);
        if (tiles[i] === "+" || tiles[i] === "E") cmd.push(["ring", x, y, r * 0.39, "#7bfcd4", 3]);
        if (items.has(i)) cmd.push(["rect", x - r * 0.26, y - r * 0.26, r * 0.52, r * 0.52, "#ffc16b", 4]);
        if (at === i) cmd.push(["circle", x, y, r * 0.29, "#81b1ff"]);
      }
      const next = (p, d) => {
        const n = p + [-w, 1, w, -1][d];
        return n < 0 ||
          n >= tiles.length ||
          tiles[n] === "#" ||
          (d % 2 === 1 && Math.floor(n / w) !== Math.floor(p / w))
          ? -1
          : n;
      };
      for (let d = 0; d < 4; d++) {
        const dir = ["up", "right", "down", "left"][d];
        if (
          !card([300, 438, 300, 162][d], [894, 1004, 1114, 1004][d], 120, 98, ["↑", "→", "↓", "←"][d]) &&
          !k.hit[dir] &&
          !k.hit["wdsa"[d]]
        )
          continue;
        const p = next(at, d);
        if (p < 0) break;
        const dest = next(p, d);
        if (items.has(p) && spec.mode === "push" && (dest < 0 || items.has(dest))) break;
        history.push([at, new Set(items), carrying]);
        at = p;
        moves++;
        if (items.has(p) && !carrying) {
          items.delete(p);
          if (spec.mode === "push") items.add(dest);
          if (spec.mode === "deliver") carrying = true;
        }
        if (tiles[p] === "E") carrying = false;
        const won =
          spec.mode === "push"
            ? Array.from(items).every((n) => tiles[n] === "+")
            : !items.size && tiles[p] === "E";
        if (won || moves >= spec.limit) outcome = [won, moves + " 步"];
        break;
      }
      if (card(550, 1130, 120, 74, "撤销", moves > 0) && moves) {
        [at, items, carrying] = history.pop();
        moves--;
      }
    }
    return JSON.stringify([cmd, outcome]);
  };
}
