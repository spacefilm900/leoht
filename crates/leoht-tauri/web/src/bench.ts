// Benchmark mode (CI only, LEOHT_BENCH_OUT): measures what a person would notice and reports it.
//
// 1. Time from process start to the first thumbnail drawn, and to "settled" (scan finished and
//    every tile on screen showing its picture or its reason; the egui smoke run's definition).
// 2. Frame times while the grid scrolls at a steady speed (requestAnimationFrame intervals).
//    The scroll is scripted (scrollTop set each frame, on the main thread), which is harsher
//    than a trackpad, whose scrolling WebKit does off the main thread.
// 3. How many tiles on screen already show their picture while scrolling (a separate, shorter
//    pass, because looking at the page costs time itself).
// 4. A jump to the middle of the folder, and the time until that screen is settled.

import { api } from "./api";
import type { State } from "./store";
import type { Layout, StartInfo } from "./types";

export interface Live {
  state: State;
  layout: Layout | null;
  scroll: HTMLDivElement | null;
}

const frame = () => new Promise<number>((resolve) => requestAnimationFrame(resolve));

async function until(test: () => boolean, timeoutMs: number): Promise<boolean> {
  const end = performance.now() + timeoutMs;
  while (performance.now() < end) {
    if (test()) return true;
    await frame();
  }
  return false;
}

/** Tiles at least partly on screen, and how many show their picture or their reason. */
export function onScreen(scroll: HTMLElement): { tiles: number; drawn: number } {
  const box = scroll.getBoundingClientRect();
  let tiles = 0;
  let drawn = 0;
  for (const cell of scroll.querySelectorAll<HTMLElement>(".cell")) {
    const r = cell.getBoundingClientRect();
    if (r.bottom <= box.top || r.top >= box.bottom) continue;
    tiles++;
    const img = cell.querySelector("img");
    if (cell.querySelector(".thumb-placeholder") || (img && img.complete && img.naturalWidth > 0)) drawn++;
  }
  return { tiles, drawn };
}

export function summary(values: number[]) {
  const v = [...values].sort((a, b) => a - b);
  const at = (q: number) => v[Math.round((v.length - 1) * q)] ?? 0;
  return {
    count: v.length,
    p50: at(0.5),
    p95: at(0.95),
    p99: at(0.99),
    max: v[v.length - 1] ?? 0,
    over20ms: v.filter((x) => x > 20).length,
    over33ms: v.filter((x) => x > 33.4).length,
  };
}

async function scrollPass(scroll: HTMLElement, seconds: number, pxPerSecond: number, look: boolean) {
  const intervals: number[] = [];
  const drawnShare: number[] = [];
  let last = await frame();
  const end = last + seconds * 1000;
  let n = 0;
  while (last < end) {
    const now = await frame();
    intervals.push(now - last);
    scroll.scrollTop += (pxPerSecond * (now - last)) / 1000;
    if (look && n++ % 6 === 0) {
      const s = onScreen(scroll);
      if (s.tiles > 0) drawnShare.push(s.drawn / s.tiles);
    }
    last = now;
  }
  const avg = drawnShare.length ? drawnShare.reduce((a, b) => a + b, 0) / drawnShare.length : null;
  return { pxPerSecond, seconds, frameMs: summary(intervals), drawnShareAvg: avg, endScrollTop: scroll.scrollTop };
}

let firstThumbAt: number | null = null;

/** Call when a thumbnail is drawn: remembers when the first one was (even before the bench starts). */
export function noteThumbDrawn(): void {
  firstThumbAt ??= Date.now();
}

/** Starts the benchmark. */
export function runBench(start: StartInfo, live: () => Live): void {
  const since = () => Date.now() - start.startedMs;
  const settled = () => {
    const { state, scroll } = live();
    if (!scroll || !state.scan?.done) return false;
    // The grid has its final length: the count taken after the scan finished has arrived.
    if (state.folder && state.folder.subfolders.length === 0 && state.folder.count !== state.folder.total) return false;
    const s = onScreen(scroll);
    return s.tiles > 0 && s.drawn === s.tiles;
  };
  void (async () => {
    const report: Record<string, unknown> = {
      userAgent: navigator.userAgent,
      devicePixelRatio: window.devicePixelRatio,
      window: [window.innerWidth, window.innerHeight],
    };
    try {
      const ok = await until(() => (live().state.folder?.count ?? 0) > 0 && live().scroll !== null, 300_000);
      report.gridMs = ok ? since() : null;
      report.settled = await until(settled, 300_000);
      report.settledMs = since();
      report.firstThumbMs = firstThumbAt === null ? null : firstThumbAt - start.startedMs;
      const { state, layout, scroll } = live();
      report.photos = state.folder?.count;
      report.scanPhotos = state.scan?.photos;
      report.layout = layout;
      if (scroll) {
        const secs = Math.max(2, start.benchScrollSeconds / 2);
        report.scrollSteady = await scrollPass(scroll, secs, 3000, false);
        report.scrollFast = await scrollPass(scroll, secs, 12000, false);
        scroll.scrollTop = 0;
        await frame();
        report.scrollLook = await scrollPass(scroll, 5, 3000, true);
        const t = performance.now();
        scroll.scrollTop = scroll.scrollHeight / 2;
        report.jumpSettled = await until(settled, 60_000);
        report.jumpSettleMs = performance.now() - t;
        report.domNodes = document.getElementsByTagName("*").length;
      }
    } catch (e) {
      report.error = String(e);
    }
    await api.benchReport(report);
  })();
}
