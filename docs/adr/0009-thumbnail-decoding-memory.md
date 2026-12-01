# ADR-0009: Thumbnail decoding stays within a memory budget (Phase 1)

* Status: Proposed (accepted when Keith approves the pull request that adds it)
* Date: 2026-12-01
* Deciders: Keith Haviland (owner), Leoht Master (coordinator)

## Context and problem statement
FR-FND-07 allows 500 MB of resident memory while browsing a 1k library. Making thumbnails of Keith's full-size photos took
836 MB (40 files) to 955 MB (400 files) on an 8-core machine: the `image` crate decodes a 24-megapixel JPEG in full (about
100 MB with its working buffers), and every worker thread did so at once. A thumbnail is 256 px wide; almost all of that
memory and time was spent on pixels that were thrown away.

## Decision drivers
* Under 500 MB for any realistic library, with no tuning by the user.
* Keep throughput (thumbnails are the slowest background job) and the look of the result.
* Pure Rust, permissive licence, no new native library (ADR-0004, ADR-0005).
* Small, testable pieces (ADR-0003).

## Considered options
1. Lower `MAX_WORKERS` (fewer threads). Simple, but it trades speed for memory on every photo, small ones included.
2. Decode a JPEG **reduced** (the decoder rebuilds each 8x8 block at 1/2, 1/4 or 1/8 size from its low-frequency
   coefficients) with `jpeg-decoder`, plus a **memory budget** that the remaining full decodes (PNG, CMYK or other JPEGs the
   reduced decoder cannot read) must reserve from. **(chosen)**
3. Link libjpeg-turbo or libvips (scaled decode built in). Fastest, but a native dependency (libvips is LGPL).

## Decision
* `leoht-thumb` decodes a JPEG with `jpeg-decoder` (MIT OR Apache-2.0, default features off, so no rayon) at the smallest
  scale whose long edge is at least twice the thumbnail's, then finishes with the existing Lanczos resize. A 24 MP photo is
  decoded as 840x560. The file is streamed, never held whole. EXIF orientation is read with `kamadak-exif` from the data the
  decoder returns, as the scanner reads it, and is applied to the finished thumbnail, not to the decoded picture.
* `MemoryBudget` (384 MiB by default, three quarters of the browsing budget, counted in worst-case estimates, so real use is lower) hands out permits sized by each decode's expected
  working memory. A decode waits for room; one bigger than the whole budget runs alone. Every decode other than the reduced
  JPEG path, and embedded previews, go through it. Progressive JPEGs keep their full-size coefficients, so they are charged
  for those at the 4:4:4 worst case (6 bytes per pixel, with both sizes rounded up to whole 96-pixel units because the decoder pads every component: a very narrow picture costs far more than width x height), and the decoder is dropped before the permit is returned. A header that would need more than `MAX_DECODE_BYTES` is refused.
* A JPEG that cannot be reduced (both axes under twice the thumbnail size, such as 640x480 for a 256 px thumbnail) is handed to the
  `image` crate's decoder: `jpeg-decoder` measured 19% slower at a full-size decode, and a small file costs little memory.
* A JPEG the reduced decoder rejects as damaged (not merely unsupported) is reported damaged: it does not fall back to the
  `image` crate's decoder, which would decode a cut-off file with a grey patch. FR-LIB-10 (the next PR) builds on that.
* JPEGs the reduced decoder does not support (CMYK, arithmetic coding, 12 bit) fall back to the full decode, under the
  budget.

## Consequences
* Measured on Keith's 40 originals, 8 cores: peak 797 MB to 57 MB, wall time 1.19 s to 0.75 s; the 400-file variant 936 MB
  to 79 MB and 11.9 s to 6.5 s. Pathological libraries (progressive JPEGs, large PNGs) are now slower, 1.2 s to 2.3 s and
  0.38 s to 0.70 s, because the budget lets two or three decodes run at once instead of eight; their peak memory falls from
  1043 and 528 MB to about 200 and 280 MB.
* Thumbnails differ slightly from before (mean 2 of 255 per pixel, worst photo 4.6, fine foliage detail only): the
  decoder's block scaling and the Lanczos filter see different pixels. Nothing visible; golden orientation tests pass.
* A new dependency, `jpeg-decoder`. It is in maintenance mode upstream, which is acceptable for a decoder that only has to
  read files; if it ever has to be replaced, only `jpeg.rs` changes.
* The budget is per process. A front end that also decodes (Phase 2 viewer) must use `MemoryBudget::shared()` too.
