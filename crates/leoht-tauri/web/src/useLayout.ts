// The grid's layout from the Rust side (the model's arithmetic), redone when the width, the
// photo size or the count changes.

import { useEffect, useState } from "react";
import { api } from "./api";
import type { Layout } from "./types";

export function useWidth(ref: React.RefObject<HTMLElement | null>): number {
  const [width, setWidth] = useState(0);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    setWidth(el.clientWidth);
    const watch = new ResizeObserver(() => setWidth(el.clientWidth));
    watch.observe(el);
    return () => watch.disconnect();
  }, [ref]);
  return width;
}

export function useLayout(width: number, tile: number, count: number): Layout | null {
  const [layout, setLayout] = useState<Layout | null>(null);
  useEffect(() => {
    if (width <= 0) return;
    let live = true;
    void api.gridLayout(width, tile, count, window.devicePixelRatio || 1).then((l) => {
      if (live) setLayout(l);
    });
    return () => {
      live = false;
    };
  }, [width, tile, count]);
  return layout;
}
