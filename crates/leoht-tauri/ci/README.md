# CI measurements for the React + Tauri proof (LM-9)

Run by `.github/workflows/tauri.yml` on a GitHub `macos-15` runner (Apple Silicon virtual
machine, no physical display). Each script writes into one results folder; `summarise.py` turns
it into the job summary and `results.json`.

| Script | Gate | What it does |
|---|---|---|
| `package.sh` | 6 | Ad-hoc signs `Leoht React.app`, zips it with `ditto` into `leoht-react-proof/` with `README.txt`, records sizes. |
| `measure.sh` | 1, 2, 6 | Generates the 2,411- and 100,000-photo synthetic libraries; time to first thumbnails (React vs egui `--smoke`, three cold runs each); scrolling frame times on 100,000 photos; idle memory of both apps. |
| `a11y.sh` | 4 | Reads the window's accessibility tree through System Events (what VoiceOver is given) and drives the folder list with real key presses. |
| `colour.sh`, `colour.py` | 3 | Writes sRGB and Display P3 test pictures (system ICC profiles), shows them in the app, screenshots, and compares with what macOS's own colour management (`sips`) makes of them. |
| `summarise.py` | all | Gate table for the job summary. |

Nothing here is needed to build or run the app.
