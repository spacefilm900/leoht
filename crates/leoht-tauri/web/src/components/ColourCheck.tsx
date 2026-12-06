// The colour check (gate 3; only with LEOHT_COLOUR_DIR): each test picture shown as it is, in a
// fixed 160-point square, with the colour the web engine reports for its centre once drawn into
// an sRGB canvas. A screenshot of this panel is compared with what macOS's own colour management
// (sips, the engine Preview uses) makes of the same files.

import { useState } from "react";
import { api, colourUrl } from "../api";

interface Reading {
  name: string;
  rgb: [number, number, number] | null;
}

const SIZE = 160;

function centre(img: HTMLImageElement): [number, number, number] | null {
  const canvas = document.createElement("canvas");
  canvas.width = img.naturalWidth;
  canvas.height = img.naturalHeight;
  const ctx = canvas.getContext("2d", { colorSpace: "srgb" });
  if (!ctx) return null;
  ctx.drawImage(img, 0, 0);
  const d = ctx.getImageData(img.naturalWidth >> 1, img.naturalHeight >> 1, 1, 1).data;
  return [d[0] ?? 0, d[1] ?? 0, d[2] ?? 0];
}

function rectOf(el: Element | null | undefined) {
  const r = el?.getBoundingClientRect();
  return r ? { x: r.x, y: r.y, w: r.width, h: r.height } : {};
}

function report(names: string[], readings: Reading[]) {
  void api.colourReport({
    readings,
    displayP3: window.matchMedia("(color-gamut: p3)").matches,
    devicePixelRatio: window.devicePixelRatio,
    screenWidth: window.screen.width,
    rects: names.map((n) => ({ name: n, ...rectOf(document.querySelector(`[data-colour="${CSS.escape(n)}"]`)) })),
    thumbs: [...document.querySelectorAll(".cell")].map((c) => ({
      name: c.getAttribute("aria-label") ?? "",
      ...rectOf(c.querySelector(".thumb img")),
    })),
    window: { screenX: window.screenX, screenY: window.screenY, w: window.innerWidth, h: window.innerHeight },
  });
}

export function ColourCheck({ names }: { names: string[] }) {
  const [readings, setReadings] = useState<Reading[]>([]);
  const record = (name: string, rgb: Reading["rgb"]) => {
    setReadings((all) => {
      const next = [...all.filter((r) => r.name !== name), { name, rgb }];
      // Once all are drawn, wait a moment for the grid's thumbnails too, then report.
      if (next.length === names.length) window.setTimeout(() => report(names, next), 4000);
      return next;
    });
  };
  const loaded = (name: string, img: HTMLImageElement) => {
    let rgb: Reading["rgb"] = null;
    try {
      rgb = centre(img);
    } catch {
      rgb = null; // a canvas the page may not read back: reported as unknown
    }
    record(name, rgb);
  };
  return (
    <aside className="colour-check" aria-label="Colour check">
      {names.map((name) => (
        <figure key={name}>
          <img
            data-colour={name}
            src={colourUrl(name)}
            crossOrigin="anonymous"
            width={SIZE}
            height={SIZE}
            alt={`Colour test ${name}`}
            onLoad={(e) => loaded(name, e.currentTarget)}
            onError={() => record(name, null)}
          />
          <figcaption>
            {name}
            {readings.find((r) => r.name === name)?.rgb?.join(", ") ?? ""}
          </figcaption>
        </figure>
      ))}
    </aside>
  );
}
