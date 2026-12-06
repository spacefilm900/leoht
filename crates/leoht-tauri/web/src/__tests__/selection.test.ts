import { describe, expect, it } from "vitest";
import { choose, emptySelection, selectAll, step } from "../selection";

describe("arrow keys in the grid", () => {
  it("moves by one photo or one row and stays inside the folder", () => {
    expect(step(5, "right", 4, 10)).toBe(6);
    expect(step(9, "right", 4, 10)).toBe(9);
    expect(step(0, "left", 4, 10)).toBe(0);
    expect(step(5, "down", 4, 10)).toBe(9);
    expect(step(7, "down", 4, 10)).toBe(9); // partial last row: lands on the last photo
    expect(step(9, "down", 4, 10)).toBe(9);
    expect(step(8, "down", 4, 10)).toBe(8);
    expect(step(5, "up", 4, 10)).toBe(1);
    expect(step(1, "up", 4, 10)).toBe(1);
    expect(step(4, "first", 4, 10)).toBe(0);
    expect(step(4, "last", 4, 10)).toBe(9);
    expect(step(-1, "right", 4, 10)).toBe(1);
  });
});

describe("selection with the Mac's modifiers", () => {
  it("a click selects one, Command toggles, Shift extends from the anchor", () => {
    let s = choose(emptySelection, 3, {});
    expect([...s.items]).toEqual([3]);
    s = choose(s, 5, { toggle: true });
    expect([...s.items].sort()).toEqual([3, 5]);
    s = choose(s, 2, { extend: true });
    expect([...s.items].sort()).toEqual([2, 3, 4, 5]);
    s = choose(s, 5, { toggle: true });
    expect(s.items.has(5)).toBe(false);
  });

  it("Command-A selects every photo", () => {
    expect(selectAll(100_000).items.size).toBe(100_000);
    expect(selectAll(0).cursor).toBeNull();
  });
});
