// The components' accessibility: roles, names and states a screen reader (VoiceOver) is given,
// and that keys and clicks reach the Rust side. The Rust side is replaced by a recorder.

import { describe, expect, it, vi, beforeEach } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";

const calls: unknown[][] = [];
vi.mock("../api", () => ({
  api: new Proxy(
    {},
    { get: (_t, name) => (...args: unknown[]) => (calls.push([name, ...args]), Promise.resolve()) },
  ),
  thumbUrl: (path: string, edge: number, g: number, p?: boolean) => `leoht://localhost/${path}?e=${edge}&g=${g}&w=${p ? "p" : "v"}`,
}));

import { Sidebar } from "../components/Sidebar";
import { SubfolderTiles } from "../components/SubfolderTiles";
import { Grid } from "../components/Grid";
import { emptySelection } from "../selection";
import type { FolderView, TreeRow } from "../types";

beforeEach(() => {
  calls.length = 0;
});

const rows: TreeRow[] = [
  { path: "", name: "Croatia 26 Images", depth: 0, total: 2411, hasChildren: true, expanded: true, selected: false },
  { path: "2:9-5:9", name: "2/9-5/9", depth: 1, total: 300, hasChildren: false, expanded: false, selected: true },
];

describe("the folder list", () => {
  it("is a tree with levels, open state, selection and spoken counts", () => {
    render(<Sidebar rows={rows} library="Croatia 26 Images" />);
    const tree = screen.getByRole("tree", { name: "Folders" });
    const items = within(tree).getAllByRole("treeitem");
    expect(items).toHaveLength(2);
    expect(items[0]?.getAttribute("aria-level")).toBe("1");
    expect(items[0]?.getAttribute("aria-expanded")).toBe("true");
    expect(items[1]?.getAttribute("aria-selected")).toBe("true");
    expect(items[1]?.getAttribute("aria-label")).toMatch(/^2\/9-5\/9, 300 photos$/);
    // Only the selected folder is in the Tab order (roving focus).
    expect(items.map((i) => i.tabIndex)).toEqual([-1, 0]);
  });

  it("puts keyboard focus on the selected folder when a library opens", () => {
    render(<Sidebar rows={rows} library="x" />);
    expect(document.activeElement).toBe(screen.getAllByRole("treeitem")[1]);
  });

  it("gives focus back to the selected folder when the focused one disappears", () => {
    const { rerender } = render(<Sidebar rows={rows} library="x" />);
    (document.activeElement as HTMLElement).blur(); // what removing the focused element does
    expect(document.activeElement).toBe(document.body);
    const moved = rows.map((r) => ({ ...r, selected: r.path === "" }));
    rerender(<Sidebar rows={moved} library="x" />);
    expect(document.activeElement).toBe(screen.getAllByRole("treeitem")[0]);
  });

  it("sends the arrow keys and clicks to the Rust side", () => {
    render(<Sidebar rows={rows} library="x" />);
    const tree = screen.getByRole("tree");
    fireEvent.keyDown(tree, { key: "ArrowDown" });
    fireEvent.keyDown(tree, { key: "ArrowLeft" });
    fireEvent.click(screen.getAllByRole("treeitem")[0]!);
    expect(calls).toEqual([
      ["folderKey", "down"],
      ["folderKey", "left"],
      ["selectFolder", ""],
    ]);
  });
});

const parent: FolderView = {
  generation: 3,
  path: "",
  name: "Croatia",
  count: 0,
  total: 5,
  subfolders: [
    { path: "Split", name: "Split", total: 1204, cover: "Split/a.jpg" },
    { path: "Hvar", name: "Hvar", total: 1, cover: null },
  ],
  countText: "",
};

describe("subfolder tiles (UX-006)", () => {
  it("are named buttons with their counts, and a click selects the folder", () => {
    render(<SubfolderTiles folder={parent} edge={256} />);
    expect(screen.getByText(/are in 2 folders/)).toBeTruthy();
    const split = screen.getByRole("button", { name: /^Split, 1,?204 photos$/ });
    expect(screen.getByRole("button", { name: "Hvar, 1 photo" })).toBeTruthy();
    fireEvent.click(split);
    expect(calls).toEqual([["selectFolder", "Split"]]);
  });
});

describe("subfolder tile covers", () => {
  it("fall back to the folder picture for a failed URL only", () => {
    const { rerender, container } = render(<SubfolderTiles folder={parent} edge={256} />);
    const img = container.querySelector("img")!;
    fireEvent.error(img);
    expect(container.querySelector("img")).toBeNull();
    // The same photo asked again in a newer view (another generation) is tried again.
    rerender(<SubfolderTiles folder={{ ...parent, generation: 4 }} edge={256} />);
    expect(container.querySelector("img")).not.toBeNull();
  });
});

describe("the photo grid", () => {
  it("is a multi-select grid with row and column counts and labelled cells", () => {
    const folder: FolderView = { ...parent, path: "Split", name: "Split", count: 100_000, subfolders: [] };
    const layout = { columns: 5, rows: 20_000, cell: 150, gap: 8, rowPitch: 180, contentHeight: 3_600_000, edge: 256 };
    const pages = new Map([[0, [{ path: "Split/a.jpg", name: "a.jpg", placeholder: null }]]]);
    render(
      <Grid
        folder={folder}
        count={100_000}
        layout={layout}
        pages={pages}
        placeholders={new Map()}
        selection={emptySelection}
        onSelection={() => {}}
        onNeed={() => {}}
        scrollRef={{ current: null }}
      />,
    );
    const grid = screen.getByRole("grid", { name: "Photos in Split" });
    expect(grid.getAttribute("aria-multiselectable")).toBe("true");
    expect(grid.getAttribute("aria-rowcount")).toBe("20000");
    expect(grid.getAttribute("aria-colcount")).toBe("5");
    expect(grid.tabIndex).toBe(0);
  });

  it("arrow keys move the cursor and select; Shift extends; Command-A selects all", () => {
    const folder: FolderView = { ...parent, path: "Split", name: "Split", count: 10, subfolders: [] };
    const layout = { columns: 4, rows: 3, cell: 150, gap: 8, rowPitch: 180, contentHeight: 532, edge: 256 };
    let sel = emptySelection;
    const props = {
      folder,
      count: 10,
      layout,
      pages: new Map(),
      placeholders: new Map(),
      onNeed: () => {},
      scrollRef: { current: null },
    };
    const { rerender } = render(<Grid {...props} selection={sel} onSelection={(s) => (sel = s)} />);
    const press = (key: string, extra = {}) => {
      fireEvent.keyDown(screen.getByRole("grid"), { key, ...extra });
      rerender(<Grid {...props} selection={sel} onSelection={(s) => (sel = s)} />);
    };
    press("ArrowRight");
    expect(sel.cursor).toBe(0);
    press("ArrowDown");
    expect(sel.cursor).toBe(4);
    press("ArrowRight", { shiftKey: true });
    expect([...sel.items].sort()).toEqual([4, 5]);
    press("End");
    expect(sel.cursor).toBe(9);
    press("a", { metaKey: true });
    expect(sel.items.size).toBe(10);
    // jsdom has no layout, so no rows are drawn: the grid then names no cell (a reference to a
    // cell that is not in the page would point at nothing).
    expect(screen.getByRole("grid").getAttribute("aria-activedescendant")).toBeNull();
  });

  it("names the cursor's cell only when that cell is drawn", () => {
    const rect = { width: 600, height: 400, x: 0, y: 0, top: 0, left: 0, right: 600, bottom: 400, toJSON() {} };
    const spies = [
      vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(rect as DOMRect),
      vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(400),
      vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(600),
    ];
    const layout = { columns: 4, rows: 25_000, cell: 150, gap: 8, rowPitch: 180, contentHeight: 4_500_000, edge: 256 };
    const folder: FolderView = { ...parent, path: "Split", name: "Split", count: 100_000, subfolders: [] };
    const props = { folder, count: 100_000, layout, pages: new Map(), placeholders: new Map(), onNeed: () => {}, scrollRef: { current: null }, onSelection: () => {} };
    const shown = { items: new Set([0]), anchor: 0, cursor: 0 };
    const { rerender } = render(<Grid {...props} selection={shown} />);
    const id = screen.getByRole("grid").getAttribute("aria-activedescendant");
    if (id) expect(document.getElementById(id)).not.toBeNull();
    // The cursor on the last photo of a 100,000-photo folder: far from the rows drawn.
    rerender(<Grid {...props} selection={{ items: new Set(), anchor: 0, cursor: 99_999 }} />);
    expect(screen.getByRole("grid").getAttribute("aria-activedescendant")).toBeNull();
    spies.forEach((s) => s.mockRestore());
  });

  it("End on a fresh grid goes to the last photo", () => {
    const layout = { columns: 4, rows: 3, cell: 150, gap: 8, rowPitch: 180, contentHeight: 532, edge: 256 };
    const folder: FolderView = { ...parent, path: "Split", name: "Split", count: 10, subfolders: [] };
    let sel = emptySelection;
    render(<Grid folder={folder} count={10} layout={layout} pages={new Map()} placeholders={new Map()} onNeed={() => {}} scrollRef={{ current: null }} selection={sel} onSelection={(s) => (sel = s)} />);
    fireEvent.keyDown(screen.getByRole("grid"), { key: "End" });
    expect(sel.cursor).toBe(9);
  });
});
