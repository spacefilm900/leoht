# Real sample photos

Keith Haviland's own travel photos, downscaled and cleaned, used as test material
(FR-FND-14, SQ-6). **39 files, about 18 MB.**

**Licence:** MIT, like the rest of the repository. Copyright (c) 2026 Keith Haviland, who took
the photographs and supplied them for publication under that licence (decision SQ-6, 2026-11-27).

**Confirmation (FR-FND-14 judge step):** on 2026-11-30 Keith Haviland confirmed that he has the right
to publish all 39 photographs under the MIT licence and that nobody in them would object.

| Folder | Files | Camera | Why it is here |
|---|---:|---|---|
| `Caribbean - Canon` | 10 | Canon EOS 5D Mark IV | camera JPEGs, one stored sideways (orientation 6); folder name with spaces |
| `Italy - Canon EOS5D` | 8 | Canon EOS 5D Mark IV | three more sideways shots; a different trip and year |
| `Svalbard - Canon EOS5D` | 3 | Canon EOS 5D Mark IV | a telephoto lens (EF100-400mm) |
| `Svalbard - Sony` | 6 | Sony DSC-RX100M5 | a second maker, EXIF with a zone offset, no lens model |
| `Croatia - iPhone` | 6 | iPhone 16 Pro Max | `.jpeg` (not `.JPG`), Display P3 profile, zone offset, one sideways |
| `Mixed - HEIC` | 6 | iPhone 12 Pro Max | HEIC, three stored sideways (`irot` box plus orientation 6) |

The 33 JPEGs are the trial-safe part. **The 6 HEIC files are not for trial builds**
(SQ-1: trials do not decode HEIC). They are only used by tests, and `cargo xtask package-trial`
refuses to put any HEIC/HEIF file into the trial zip.

## What was done to them

`prepare.py` (kept here, so the work can be repeated) takes the originals, which are **not**
in the repository, and writes these copies:

* **Downscaled** to a long edge of 2048 px (the originals are 4032 to 6720 px and 1.4 to 17 MB;
  Keith's full-size originals are used for local performance checks only, never committed).
* **Orientation kept as the camera stored it**: pixels are downscaled sideways, not rotated
  upright, and the EXIF `Orientation` tag stays, so these files still test rotation.
* **Removed:** GPS (seven of the originals had precise coordinates), body, lens and internal
  serial numbers, owner/artist/copyright fields, Apple identifiers (`PhotoIdentifier`,
  `ContentIdentifier`, `HostComputer`), maker notes (including the Sony face-detection data),
  XMP, IPTC, embedded thumbnails and software names.
* **Kept** (what the trials need): capture date and time with sub-seconds and zone offset,
  camera make and model, lens model, exposure settings, orientation, colour space, ICC profile,
  pixel size. `cargo xtask check-privacy` is an allow-list of exactly those tags; it runs in CI
  and fails on anything else.
* **One photo left out:** `IMG_0813.HEIC` shows a house and a street with a parked car, and carried
  exact GPS coordinates.

No person is recognisable in any picture (one shows a boat load of people from behind). The
capture dates and the zone offsets are kept on purpose; they place the photos in a year and a
region, but no address.
