Leoht React (proof build, LM-9) — for Keith only
================================================

This is the React + Tauri version of Leoht's browser, built to compare with the egui
trial (Gt-BRW-1). It reads your photos and never changes them. It is unsigned (only an
ad-hoc signature), so macOS needs the one Terminal line below the first time.

1. Unzip leoht-react-proof-macos-arm64.zip in Downloads (double-click it).
2. Open Terminal and paste this whole line, then press Return:

   APP="$(find ~/Downloads -maxdepth 4 -type d -name 'Leoht React.app' -print -quit)" && echo "$APP" && xattr -dr com.apple.quarantine "$APP" && open "$APP"

   (It finds the app wherever the unzip put it, clears the "downloaded" mark, and opens it.
   If it prints a blank line, the app was not found in Downloads.)
3. Click "Choose a folder…" (or press Command-O) and pick your Croatia folder.

Try: the folder list on the left (arrow keys work), clicking a folder that only holds other
folders (you should see tiles), scrolling, Command-plus / Command-minus for photo size, and
Command-click / Shift-click to select.

Where it keeps things: its catalogue and thumbnails go in Leoht's usual working folder
(the same place as the egui app outside the trial). To remove it: drag "Leoht React.app"
to the Bin.
