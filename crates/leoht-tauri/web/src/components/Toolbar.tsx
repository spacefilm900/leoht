// The bar above the photos: the folder's name and count, and the photo size. Its empty space
// drags the window, as a Mac title bar does.

import { photos } from "../format";
import type { FolderView } from "../types";

export interface ToolbarProps {
  folder: FolderView | null;
  tile: number;
  onTile: (size: number) => void;
  selected: number;
}

export function Toolbar({ folder, tile, onTile, selected }: ToolbarProps) {
  return (
    <header className="toolbar" data-tauri-drag-region>
      <div className="toolbar-title" data-tauri-drag-region>
        <h1>{folder?.name ?? "Leoht"}</h1>
        {folder && (
          <span className="toolbar-sub">
            {folder.count && folder.count > 0 ? photos(folder.count) : photos(folder.total)}
            {selected > 0 ? ` · ${selected.toLocaleString()} selected` : ""}
          </span>
        )}
      </div>
      <label className="size">
        <span className="visually-hidden">Photo size</span>
        <input
          type="range"
          min={64}
          max={512}
          step={16}
          value={tile}
          onChange={(e) => onTile(Number(e.target.value))}
          aria-label="Photo size"
        />
      </label>
    </header>
  );
}
