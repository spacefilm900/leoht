# Time-boxed proofs (how LM-9 was run)

A proof answers one question with measurements before a big decision, within a fixed time box.
LM-9 asked whether React + Tauri v2 can replace egui and the planned Swift UI.

1. **Gates first.** The questions and pass marks were set before any code (smooth scrolling of
   100,000 photos, first thumbnails against egui, colour, keyboard and accessibility, licences,
   size and memory, code standards). Each gate is reported as pass, fail or not measured, never
   rounded up.
2. **Measure where the user is.** Mac numbers come from GitHub's macOS runners, by scripts kept
   in the repository (`crates/leoht-tauri/ci/`), so anyone can re-run them.
3. **Same engine, same rules.** The proof may not change engine crates or move logic into the new
   language; the UI boundary check and `cargo deny` run as usual.
4. **Draft PR only.** The proof is a draft PR with a downloadable, unsigned build as a workflow
   artifact (no release). Keith decides; agents never merge it.
5. **Write it down.** A spike report with the evidence (`spikes/`), and an ADR marked Proposed
   that names what it would supersede.
