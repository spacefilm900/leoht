// A folder with no photos of its own but folders inside it shows those folders as tiles (UX-006):
// a cover picture, the name and how many photos; clicking one selects that folder.

import { useState } from "react";
import { api, thumbUrl } from "../api";
import { count, photos } from "../format";
import type { FolderView } from "../types";

export interface SubfolderTilesProps {
  folder: FolderView;
  edge: number;
}

export function SubfolderTiles({ folder, edge }: SubfolderTilesProps) {
  const n = folder.subfolders.length;
  // A cover URL that will not load falls back to the folder picture, never a broken image. The
  // URL carries the generation and size, so a later try of the same photo is not blocked.
  const [broken, setBroken] = useState<Set<string>>(new Set());
  return (
    <section className="subfolders" aria-label={`Folders in ${folder.name}`}>
      <p className="subfolders-hint">
        {`The photos in ${folder.name} are in ${n === 1 ? "1 folder" : `${count(n)} folders`}. Choose one to see its photos.`}
      </p>
      <ul className="subfolder-grid" role="list">
        {folder.subfolders.map((tile) => {
          const url = tile.cover ? thumbUrl(tile.cover, edge, folder.generation) : null;
          return (
          <li key={tile.path}>
            <button
              type="button"
              className="subfolder-tile"
              aria-label={`${tile.name}, ${photos(tile.total)}`}
              onClick={() => void api.selectFolder(tile.path)}
            >
              <span className="subfolder-cover">
                {url && !broken.has(url) ? (
                  <img
                    src={url}
                    alt=""
                    decoding="async"
                    draggable={false}
                    onError={() => setBroken((b) => new Set(b).add(url))}
                  />
                ) : (
                  <span className="folder-glyph" aria-hidden="true" />
                )}
              </span>
              <span className="subfolder-name">{tile.name}</span>
              <span className="subfolder-count">{photos(tile.total)}</span>
            </button>
          </li>
          );
        })}
      </ul>
    </section>
  );
}
