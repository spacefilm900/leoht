// The only place that talks to the Rust side: Tauri commands, events, and thumbnail addresses.

import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  Failure,
  FolderView,
  Layout,
  PlaceholderNews,
  Rows,
  ScanState,
  StartInfo,
  TreeRow,
} from "./types";

/** Every message the Rust side sends, by event name. */
export interface Events {
  "leoht:opened": string;
  "leoht:tree": TreeRow[];
  "leoht:scan": ScanState;
  "leoht:folder": FolderView;
  "leoht:rows": Rows;
  "leoht:failure": Failure;
  "leoht:placeholder": PlaceholderNews;
}

export type EventName = keyof Events;

/** Listens to one kind of message. */
export function on<K extends EventName>(name: K, handler: (payload: Events[K]) => void): Promise<UnlistenFn> {
  return listen<Events[K]>(name, (event) => handler(event.payload));
}

export const api = {
  ready: () => invoke<StartInfo>("ready"),
  chooseFolder: () => invoke<void>("choose_folder"),
  selectFolder: (path: string) => invoke<void>("select_folder", { path }),
  toggleFolder: (path: string) => invoke<void>("toggle_folder", { path }),
  folderKey: (key: "up" | "down" | "left" | "right") => invoke<void>("folder_key", { key }),
  requestRows: (generation: number, start: number, len: number) =>
    invoke<void>("request_rows", { generation, start, len }),
  gridLayout: (width: number, tile: number, count: number, scale: number) =>
    invoke<Layout>("grid_layout", { width, tile, count, scale }),
  benchReport: (report: unknown) => invoke<void>("bench_report", { report }),
  colourReport: (report: unknown) => invoke<void>("colour_report", { report }),
};

/**
 * The address of a photo's thumbnail on Leoht's own protocol. The bytes come straight from the
 * thumbnail file; `g` ties the request to the view, `w=p` marks prefetch (lower priority).
 */
export function thumbUrl(path: string, edge: number, generation: number, prefetch = false): string {
  const base = hasTauri() ? convertFileSrc(path, "leoht") : `leoht://localhost/${encodeURIComponent(path)}`;
  return `${base}?e=${edge}&g=${generation}&w=${prefetch ? "p" : "v"}`;
}

function hasTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** The address of a colour-check picture (shown as it is, not as a thumbnail). */
export function colourUrl(name: string): string {
  const base = hasTauri() ? convertFileSrc("~colour", "leoht") : "leoht://localhost/~colour";
  return `${base.replace(/%7E/gi, "~")}/${encodeURIComponent(name)}`;
}
