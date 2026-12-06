// The window: folder list on the left, the selected folder's photos (or its folders, or a
// welcome) on the right, a status line at the bottom.

import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "./api";
import { runBench } from "./bench";
import { ColourCheck } from "./components/ColourCheck";
import { Grid, PAD } from "./components/Grid";
import { Sidebar } from "./components/Sidebar";
import { SubfolderTiles } from "./components/SubfolderTiles";
import { Toolbar } from "./components/Toolbar";
import { Welcome } from "./components/Welcome";
import { emptySelection, type Selection } from "./selection";
import { PAGE, missingPages } from "./store";
import { useLayout, useWidth } from "./useLayout";
import { useLeoht } from "./useLeoht";

const TILE_DEFAULT = 160;

export function App() {
  const { state, start } = useLeoht();
  const { folder } = state;
  const [tile, setTile] = useState(TILE_DEFAULT);
  const [selection, setSelection] = useState<Selection>(emptySelection);
  const main = useRef<HTMLDivElement>(null);
  const scroll = useRef<HTMLDivElement>(null);
  const asked = useRef(new Set<number>());
  const width = useWidth(main);
  const count = folder?.count ?? 0;
  const layout = useLayout(Math.max(0, width - 2 * PAD), tile, count);
  const generation = folder?.generation ?? -1;

  // A new view: nothing selected, nothing asked.
  useEffect(() => {
    setSelection(emptySelection);
    asked.current = new Set();
    scroll.current?.scrollTo({ top: 0 });
  }, [generation]);
  // A new count (the scan found more): the pages may have moved, so ask again.
  useEffect(() => {
    asked.current = new Set();
  }, [count]);

  useEffect(() => {
    const title = folder ? `${folder.name} — Leoht` : "Leoht";
    document.title = title;
    if ("__TAURI_INTERNALS__" in window) void getCurrentWindow().setTitle(title).catch(() => {});
  }, [folder?.name]);

  const onNeed = useCallback(
    (first: number, last: number) => {
      const have = new Set([...state.pages.keys(), ...asked.current]);
      for (const page of missingPages(first, last, count, have)) {
        asked.current.add(page);
        void api.requestRows(generation, page * PAGE, PAGE);
      }
    },
    [state.pages, count, generation],
  );

  // The benchmark reads the latest state through this, not a stale copy.
  const latest = useRef({ state, layout, scroll: scroll.current });
  latest.current = { state, layout, scroll: scroll.current };
  const thumbLoaded = useRef<(() => void) | undefined>(undefined);
  useEffect(() => {
    if (start?.bench) thumbLoaded.current = runBench(start, () => latest.current);
  }, [start]);

  // Command-plus and Command-minus change the photo size, as in the egui app.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey)) return;
      if (e.key === "=" || e.key === "+") setTile((t) => Math.min(512, t + 32));
      if (e.key === "-") setTile((t) => Math.max(64, t - 32));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const subfolders = folder !== null && folder.subfolders.length > 0 && count === 0;
  return (
    <div className="window">
      <Sidebar rows={state.tree} library={state.library} />
      <main className="main" aria-label="Photos">
        <Toolbar folder={folder} tile={tile} onTile={setTile} selected={selection.items.size} />
        {state.failure && (
          <div className="banner" role="alert">
            <strong>{state.failure.title}</strong> {state.failure.explanation} {state.failure.nextStep}
          </div>
        )}
        <div className="content" ref={main}>
          {state.library === null && start && <Welcome strings={start.strings} />}
          {subfolders && folder && <SubfolderTiles folder={folder} edge={layout?.edge ?? 256} />}
          {folder && count > 0 && layout && (
            <Grid
              folder={folder}
              count={count}
              layout={layout}
              pages={state.pages}
              placeholders={state.placeholders}
              selection={selection}
              onSelection={setSelection}
              onNeed={onNeed}
              onThumbLoad={() => thumbLoaded.current?.()}
              scrollRef={scroll}
            />
          )}
          {folder && folder.count === 0 && !subfolders && start && (
            <div className="empty">
              <h2>{start.strings.folderEmptyTitle}</h2>
              <p>{start.strings.folderEmptyHint}</p>
            </div>
          )}
        </div>
        <footer className="status" role="status" aria-live="polite">
          {state.scan?.status ?? ""}
        </footer>
      </main>
      {start && start.colour.length > 0 && <ColourCheck names={start.colour} />}
    </div>
  );
}

