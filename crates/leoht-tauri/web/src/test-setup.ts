// Vitest set-up: jsdom has no ResizeObserver or devicePixelRatio changes; the components only
// need them to exist.
class NoResize {
  observe() {}
  unobserve() {}
  disconnect() {}
}
(globalThis as unknown as { ResizeObserver: unknown }).ResizeObserver ??= NoResize;
