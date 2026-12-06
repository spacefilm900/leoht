// The folder list: an accessible tree (role="tree") drawn from the rows the Rust side sends.
// Keys go to the Rust side, which applies the model's rules (Finder's list: Up and Down move,
// Right opens or steps in, Left closes or steps out) and sends back the new rows.

import { useEffect, useRef } from "react";
import { api } from "../api";
import { count } from "../format";
import type { TreeRow } from "../types";

const KEYS: Record<string, "up" | "down" | "left" | "right"> = {
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
};

export interface SidebarProps {
  rows: TreeRow[];
  library: string | null;
}

export function Sidebar({ rows, library }: SidebarProps) {
  const tree = useRef<HTMLUListElement>(null);
  const selected = rows.find((r) => r.selected);
  const focusedOnce = useRef(false);

  // A keyboard user starts in the folder list: focus the selected folder when the first one is
  // selected, unless focus is already somewhere (a click, or a text field).
  useEffect(() => {
    if (focusedOnce.current || !selected) return;
    focusedOnce.current = true;
    const active = document.activeElement;
    if (active && active !== document.body) return;
    tree.current?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
  }, [selected]);

  // Keep keyboard focus on the selected folder when the list has focus.
  useEffect(() => {
    const list = tree.current;
    // Focus in the list moves with the selection; so does focus that fell to the page when the
    // focused folder disappeared. Focus on another control stays where it is.
    const active = document.activeElement;
    if (!list || !(list.contains(active) || active === document.body)) return;
    list.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
  }, [selected?.path]);

  const onKey = (e: React.KeyboardEvent) => {
    const key = KEYS[e.key];
    if (!key) return;
    e.preventDefault();
    void api.folderKey(key);
  };

  return (
    <nav className="sidebar" aria-label="Folders">
      <div className="sidebar-top" data-tauri-drag-region />
      <h2 className="sidebar-heading">{library ?? "Leoht"}</h2>
      <ul ref={tree} role="tree" aria-label="Folders" className="tree" onKeyDown={onKey}>
        {rows.map((row, i) => {
          const focusable = row.selected || (!selected && i === 0);
          return (
            <li
              key={row.path}
              role="treeitem"
              aria-level={row.depth + 1}
              aria-selected={row.selected}
              aria-expanded={row.hasChildren ? row.expanded : undefined}
              aria-label={`${row.name}, ${count(row.total)} photos`}
              tabIndex={focusable ? 0 : -1}
              className={row.selected ? "tree-row selected" : "tree-row"}
              style={{ paddingLeft: 10 + row.depth * 14 }}
              onClick={() => void api.selectFolder(row.path)}
            >
              <span
                className={row.hasChildren ? (row.expanded ? "disclosure open" : "disclosure") : "disclosure none"}
                aria-hidden="true"
                onClick={(e) => {
                  if (!row.hasChildren) return;
                  e.stopPropagation();
                  void api.toggleFolder(row.path);
                }}
              />
              <span className="folder-icon" aria-hidden="true" />
              <span className="tree-name">{row.name}</span>
              <span className="tree-count" aria-hidden="true">
                {count(row.total)}
              </span>
            </li>
          );
        })}
      </ul>
    </nav>
  );
}
