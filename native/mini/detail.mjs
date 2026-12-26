// The detail view keeps the same loop and progress, and accepts a full drag.
export function detail(input) {
  let active = null;
  return (kind, p) => {
    if (kind === "down" && active === null) active = p.identifier;
    if (active !== p.identifier) return;
    input[kind](p);
    if (kind === "up" || kind === "cancel") active = null;
  };
}
