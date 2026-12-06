// Which photos are selected, and where the keyboard cursor goes. Plain functions, tested alone.
// The arrow-key moves are the model's (leoht_ui_model::grid::Step): one photo left or right, one
// row up or down, first, last; always clamped to the folder.

export type Step = "left" | "right" | "up" | "down" | "first" | "last";

export function step(index: number, how: Step, columns: number, count: number): number {
  if (count <= 0) return 0;
  const last = count - 1;
  const cols = Math.max(1, columns);
  const at = Math.min(Math.max(0, index), last);
  switch (how) {
    case "left":
      return Math.max(0, at - 1);
    case "right":
      return Math.min(last, at + 1);
    case "up":
      return at - cols >= 0 ? at - cols : at;
    case "down":
      if (at + cols <= last) return at + cols;
      // A partial last row: from a column it lacks, go to the last photo (as the model does);
      // already on the last row, stay.
      return Math.floor(at / cols) < Math.floor(last / cols) ? last : at;
    case "first":
      return 0;
    case "last":
      return last;
  }
}

export interface Selection {
  /** Selected positions. */
  items: Set<number>;
  /** Where a Shift-extend starts from. */
  anchor: number | null;
  /** The keyboard cursor. */
  cursor: number | null;
}

export const emptySelection: Selection = { items: new Set(), anchor: null, cursor: null };

/** A click (or a key move) on `index`, with the Mac's modifiers: Command toggles, Shift extends. */
export function choose(sel: Selection, index: number, mods: { toggle?: boolean; extend?: boolean }): Selection {
  if (mods.extend && sel.anchor !== null) {
    const [a, b] = sel.anchor < index ? [sel.anchor, index] : [index, sel.anchor];
    const items = new Set<number>();
    for (let i = a; i <= b; i++) items.add(i);
    return { items, anchor: sel.anchor, cursor: index };
  }
  if (mods.toggle) {
    const items = new Set(sel.items);
    if (items.has(index)) items.delete(index);
    else items.add(index);
    return { items, anchor: index, cursor: index };
  }
  return { items: new Set([index]), anchor: index, cursor: index };
}

/** Command-A: every position (100,000 photos is about a megabyte of numbers). */
export function selectAll(count: number): Selection {
  const items = new Set<number>();
  for (let i = 0; i < count; i++) items.add(i);
  return { items, anchor: 0, cursor: count > 0 ? count - 1 : null };
}
