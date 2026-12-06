// The web view's state and how each message from the Rust side changes it. A plain reducer, so
// it is tested without a window. Pages of photos are kept per view (generation); a new view or a
// new count drops them.

import type { Failure, FolderView, Photo, Rows, ScanState, TreeRow } from "./types";

/** Photos per page asked of the Rust side. */
export const PAGE = 256;

export interface State {
  library: string | null;
  tree: TreeRow[];
  scan: ScanState | null;
  folder: FolderView | null;
  /** Photos by position, for the current folder view only. */
  pages: Map<number, Photo[]>;
  /** Words for photos that cannot be drawn, by path. */
  placeholders: Map<string, string>;
  failure: Failure | null;
}

export const initialState: State = {
  library: null,
  tree: [],
  scan: null,
  folder: null,
  pages: new Map(),
  placeholders: new Map(),
  failure: null,
};

export type Action =
  | { type: "opened"; name: string }
  | { type: "tree"; rows: TreeRow[] }
  | { type: "scan"; scan: ScanState }
  | { type: "folder"; folder: FolderView }
  | { type: "rows"; rows: Rows }
  | { type: "placeholder"; path: string; text: string }
  | { type: "failure"; failure: Failure | null };

export function reduce(state: State, action: Action): State {
  switch (action.type) {
    case "opened":
      return { ...initialState, library: action.name };
    case "tree":
      return { ...state, tree: action.rows };
    case "scan":
      return { ...state, scan: action.scan };
    case "folder": {
      const old = state.folder;
      // Same view and same count: keep the pages. Otherwise they may be stale.
      const keep = old !== null && old.generation === action.folder.generation && old.count === action.folder.count;
      return { ...state, folder: action.folder, pages: keep ? state.pages : new Map() };
    }
    case "rows": {
      if (state.folder === null || action.rows.generation !== state.folder.generation) return state;
      const pages = new Map(state.pages);
      pages.set(Math.floor(action.rows.start / PAGE), action.rows.photos);
      return { ...state, pages };
    }
    case "placeholder": {
      const placeholders = new Map(state.placeholders);
      placeholders.set(action.path, action.text);
      return { ...state, placeholders };
    }
    case "failure":
      return { ...state, failure: action.failure };
  }
}

/** The photo at `index`, if its page has arrived. */
export function photoAt(pages: Map<number, Photo[]>, index: number): Photo | undefined {
  return pages.get(Math.floor(index / PAGE))?.[index % PAGE];
}

/** The pages covering photos `first..=last` (clamped to `count`) not yet in `have`. */
export function missingPages(first: number, last: number, count: number, have: Set<number>): number[] {
  if (count <= 0 || last < first) return [];
  const from = Math.floor(Math.max(0, first) / PAGE);
  const to = Math.floor(Math.min(count - 1, last) / PAGE);
  const out: number[] = [];
  for (let p = from; p <= to; p++) if (!have.has(p)) out.push(p);
  return out;
}
