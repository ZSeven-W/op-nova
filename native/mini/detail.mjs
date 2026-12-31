// Keep independent pointer IDs in the detail view. Feed swipes stay with Douyin.
export function detail(input) {
  const active = new Set();
  return (kind, p) => {
    if (kind === "down") active.add(p.identifier);
    if (!active.has(p.identifier)) return;
    input[kind](p);
    if (kind === "up" || kind === "cancel") active.delete(p.identifier);
  };
}
