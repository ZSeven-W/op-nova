// Leave scrolling and the primary entry button to Douyin. Only a completed
// tap within a small radius is handed to the game. Never capture feed swipes.
export function feed(input) {
  let start = null,
    last = -Infinity;
  return (kind, p) => {
    if (kind === "down") {
      start = p;
      return;
    }
    if (!start || p.identifier !== start.identifier) return;
    if (kind === "cancel" || Math.hypot(p.clientX - start.clientX, p.clientY - start.clientY) > 10) {
      start = null;
      return;
    }
    if (kind === "up") {
      start = null;
      const t = Date.now();
      if (t - last < 300) return;
      last = t;
      input.down(p);
      input.up(p);
    }
  };
}
