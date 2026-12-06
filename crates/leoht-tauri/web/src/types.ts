// The data the Rust side sends (crates/leoht-tauri/src/dto.rs, layout.rs, start.rs), mirrored.
// The web view draws these; it decides nothing about folders, counts or files itself.

export interface TreeRow {
  path: string;
  name: string;
  depth: number;
  total: number;
  hasChildren: boolean;
  expanded: boolean;
  selected: boolean;
}

export interface ScanState {
  done: boolean;
  photos: number;
  damaged: number;
  status: string;
}

export interface SubfolderTile {
  path: string;
  name: string;
  total: number;
  cover: string | null;
}

export interface FolderView {
  generation: number;
  path: string;
  name: string;
  count: number | null;
  total: number;
  subfolders: SubfolderTile[];
  countText: string;
}

export interface Photo {
  path: string;
  name: string;
  placeholder: string | null;
}

export interface Rows {
  generation: number;
  start: number;
  photos: Photo[];
}

export interface Failure {
  title: string;
  explanation: string;
  nextStep: string;
}

export interface PlaceholderNews {
  path: string;
  text: string;
}

export interface Layout {
  columns: number;
  rows: number;
  cell: number;
  gap: number;
  rowPitch: number;
  contentHeight: number;
  edge: number;
}

export interface StartInfo {
  bench: boolean;
  benchScrollSeconds: number;
  startedMs: number;
  platform: "macos" | "windows" | "linux";
  colour: string[];
  strings: Record<string, string>;
}
