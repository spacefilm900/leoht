// The photo grid: virtualised (only the rows in view, plus two ahead, exist in the page), laid out
// by the model's arithmetic (sent as `layout`), with the Mac's selection rules and arrow keys.
// It asks for pages of photos as they come into view and for thumbnails by address.

import { memo, useEffect } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { thumbUrl } from "../api";
import { photoAt } from "../store";
import { choose, selectAll, step, type Selection, type Step } from "../selection";
import type { FolderView, Layout, Photo } from "../types";
import { Thumb } from "./Thumb";

/** Rows kept beyond the screen, the model's MAX_PREFETCH_ROWS. */
const OVERSCAN = 2;
/** Space around the grid, in points (matches the CSS). */
export const PAD = 16;

const ARROWS: Record<string, Step> = {
  ArrowLeft: "left",
  ArrowRight: "right",
  ArrowUp: "up",
  ArrowDown: "down",
  Home: "first",
  End: "last",
};

export interface GridProps {
  folder: FolderView;
  count: number;
  layout: Layout;
  pages: Map<number, Photo[]>;
  placeholders: Map<string, string>;
  selection: Selection;
  onSelection: (s: Selection) => void;
  onNeed: (first: number, last: number) => void;
  onThumbLoad?: () => void;
  scrollRef: React.RefObject<HTMLDivElement | null>;
}

export function Grid(props: GridProps) {
  const { folder, count, layout, pages, placeholders, selection, onSelection, onNeed, scrollRef } = props;
  const columns = layout.columns;
  const rows = useVirtualizer({
    count: layout.rows,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => layout.rowPitch,
    overscan: OVERSCAN,
    paddingStart: PAD,
    paddingEnd: PAD,
  });
  useEffect(() => rows.measure(), [layout.rowPitch, rows]);
  const items = rows.getVirtualItems();
  const firstRow = items[0]?.index ?? 0;
  const lastRow = items[items.length - 1]?.index ?? -1;
  useEffect(() => {
    if (lastRow >= 0) onNeed(firstRow * columns, (lastRow + 1) * columns - 1 + 256);
  }, [firstRow, lastRow, columns, onNeed, folder.generation, count, pages.size]);

  // Rows wholly outside the viewport are prefetch: their thumbnails are asked for at low priority.
  const el = scrollRef.current;
  const top = (el?.scrollTop ?? 0) - PAD;
  const height = el?.clientHeight ?? 0;
  const seenFirst = Math.floor(top / layout.rowPitch);
  const seenLast = Math.floor((top + height) / layout.rowPitch);

  const move = (how: Step, extend: boolean) => {
    // The first key press lands on the first photo (the last, for End); later ones move the cursor.
    const next =
      selection.cursor === null ? (how === "last" ? Math.max(0, count - 1) : 0) : step(selection.cursor, how, columns, count);
    onSelection(choose(selection, next, { extend }));
    rows.scrollToIndex(Math.floor(next / columns), { align: "auto" });
  };
  const onKey = (e: React.KeyboardEvent) => {
    const how = ARROWS[e.key];
    if (how) {
      e.preventDefault();
      move(how, e.shiftKey);
    } else if (e.key === "a" && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      onSelection(selectAll(count));
    }
  };

  // Only name the cursor's cell while it is drawn: the grid draws the rows in view, and Command-A
  // puts the cursor on the last photo without scrolling to it.
  const cursorRow = selection.cursor !== null ? Math.floor(selection.cursor / columns) : -1;
  const cursorId = items.some((r) => r.index === cursorRow) ? `photo-${selection.cursor}` : undefined;
  return (
    <div
      ref={scrollRef}
      className="grid-scroll"
      role="grid"
      aria-label={`Photos in ${folder.name}`}
      aria-rowcount={layout.rows}
      aria-colcount={columns}
      aria-multiselectable="true"
      aria-activedescendant={cursorId}
      tabIndex={0}
      onKeyDown={onKey}
    >
      <div style={{ height: rows.getTotalSize(), position: "relative" }}>
        {items.map((row) => (
          <GridRow
            key={row.key}
            index={row.index}
            start={row.start}
            layout={layout}
            count={count}
            folder={folder}
            pages={pages}
            placeholders={placeholders}
            selection={selection}
            prefetch={row.index < seenFirst || row.index > seenLast}
            onClick={(i, e) => onSelection(choose(selection, i, { toggle: e.metaKey, extend: e.shiftKey }))}
            onThumbLoad={props.onThumbLoad}
          />
        ))}
      </div>
    </div>
  );
}

interface RowProps {
  index: number;
  start: number;
  layout: Layout;
  count: number;
  folder: FolderView;
  pages: Map<number, Photo[]>;
  placeholders: Map<string, string>;
  selection: Selection;
  prefetch: boolean;
  onClick: (index: number, e: React.MouseEvent) => void;
  onThumbLoad?: () => void;
}

const GridRow = memo(function GridRow(p: RowProps) {
  const { layout } = p;
  const first = p.index * layout.columns;
  const cells = [];
  for (let col = 0; col < layout.columns && first + col < p.count; col++) {
    const i = first + col;
    const photo = photoAt(p.pages, i);
    const selected = p.selection.items.has(i);
    const cursor = p.selection.cursor === i;
    cells.push(
      <div
        key={col}
        id={`photo-${i}`}
        role="gridcell"
        aria-colindex={col + 1}
        aria-selected={selected}
        aria-label={photo ? photo.name : "Loading"}
        className={`cell${selected ? " selected" : ""}${cursor ? " cursor" : ""}`}
        style={{ left: PAD + col * (layout.cell + layout.gap), width: layout.cell }}
        onClick={(e) => p.onClick(i, e)}
      >
        <Thumb
          url={photo && !photo.placeholder ? thumbUrl(photo.path, layout.edge, p.folder.generation, p.prefetch) : null}
          size={layout.cell}
          placeholder={photo ? (photo.placeholder ?? p.placeholders.get(photo.path) ?? null) : null}
          onLoad={p.onThumbLoad}
        />
        <div className="caption">{photo?.name ?? ""}</div>
      </div>,
    );
  }
  return (
    <div
      role="row"
      aria-rowindex={p.index + 1}
      className="grid-row"
      style={{ transform: `translateY(${p.start}px)`, height: layout.rowPitch - layout.gap }}
    >
      {cells}
    </div>
  );
});
