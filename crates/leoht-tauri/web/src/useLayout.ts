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

/** The display's pixels per point, following the window to a display with another scale. */
export function useScale(): number {
  const [scale, setScale] = useState(window.devicePixelRatio || 1);
  useEffect(() => {
    // A media query on the current ratio changes when the ratio does; then watch the new one.
    const query = window.matchMedia?.(`(resolution: ${scale}dppx)`);
    if (!query) return;
    const onChange = () => setScale(window.devicePixelRatio || 1);
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, [scale]);
  return scale;
}

export function useLayout(width: number, tile: number, count: number): Layout | null {
  const [layout, setLayout] = useState<Layout | null>(null);
  const scale = useScale();
  useEffect(() => {
    if (width <= 0) return;
    let live = true;
    void api.gridLayout(width, tile, count, scale).then((l) => {
      if (live) setLayout(l);
    });
    return () => {
      live = false;
    };
  }, [width, tile, count, scale]);
  return layout;
}
