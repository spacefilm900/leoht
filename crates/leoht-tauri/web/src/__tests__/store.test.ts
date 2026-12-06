import { describe, expect, it } from "vitest";
import { PAGE, initialState, missingPages, photoAt, reduce } from "../store";
import type { FolderView } from "../types";

const folder = (generation: number, count: number | null): FolderView => ({
  generation,
  path: "a",
  name: "a",
  count,
  total: count ?? 0,
  subfolders: [],
  countText: "",
});

describe("the state reducer", () => {
  it("keeps pages for the current view and drops answers for an old one", () => {
    let s = reduce(initialState, { type: "folder", folder: folder(5, 600) });
    s = reduce(s, { type: "rows", rows: { generation: 5, start: PAGE, photos: [{ path: "x", name: "x", placeholder: null }] } });
    s = reduce(s, { type: "rows", rows: { generation: 4, start: 0, photos: [{ path: "old", name: "old", placeholder: null }] } });
    expect(photoAt(s.pages, PAGE)?.path).toBe("x");
    expect(photoAt(s.pages, 0)).toBeUndefined();
  });

  it("drops the pages when the view or the count changes", () => {
    let s = reduce(initialState, { type: "folder", folder: folder(5, 10) });
    s = reduce(s, { type: "rows", rows: { generation: 5, start: 0, photos: [] } });
    expect(reduce(s, { type: "folder", folder: folder(5, 10) }).pages.size).toBe(1);
    expect(reduce(s, { type: "folder", folder: folder(5, 11) }).pages.size).toBe(0);
    expect(reduce(s, { type: "folder", folder: folder(6, 10) }).pages.size).toBe(0);
  });

  it("starts afresh when another folder is opened", () => {
    const s = reduce({ ...initialState, tree: [{ path: "", name: "x", depth: 0, total: 1, hasChildren: false, expanded: false, selected: true }] }, { type: "opened", name: "Croatia" });
    expect(s.library).toBe("Croatia");
    expect(s.tree).toEqual([]);
  });
});

describe("pages to ask for", () => {
  it("covers the range, clamped to the folder, skipping pages already there", () => {
    expect(missingPages(0, 10, 5, new Set())).toEqual([0]);
    expect(missingPages(PAGE - 1, PAGE * 2 + 1, 100_000, new Set([1]))).toEqual([0, 2]);
    expect(missingPages(0, 10, 0, new Set())).toEqual([]);
    expect(missingPages(5, 1, 100, new Set())).toEqual([]);
  });
});
