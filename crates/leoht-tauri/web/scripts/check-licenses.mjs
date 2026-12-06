// npm licence check for the React front end (LM-9 gate 5), the counterpart of cargo-deny.
//
// Shipped packages (`dependencies`, bundled into the app) may only use permissive licences.
// Build and test tools (`devDependencies`, never shipped) may also use the named exceptions
// below, each flagged on every run. Anything MPL, GPL, LGPL, AGPL, EUPL, SSPL or unknown that is
// not listed fails the check. Run: `npm run licenses`.

import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import path from "node:path";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..");
const bin = path.join(root, "node_modules", ".bin", "license-checker-rseidelsohn");

/** The licences any package may use (the same as deny.toml's list, plus npm-common ones). */
const PERMISSIVE = new Set([
  "MIT", "ISC", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "0BSD", "Zlib", "CC0-1.0",
  "Unicode-3.0", "BlueOak-1.0.0", "Apache-2.0 OR MIT", "MIT OR Apache-2.0",
]);

/** Build-time-only exceptions: package name -> why it is acceptable. Shown on every run. */
const DEV_EXCEPTIONS = {
  lightningcss: "MPL-2.0: Vite's CSS minifier, runs at build time only; nothing of it ships",
  "lightningcss-": "MPL-2.0: the platform binary of the same minifier (build time only)",
  "spdx-exceptions": "CC-BY-3.0: licence-name data used by the licence checker itself",
  "spdx-ranges": "MIT AND CC-BY-3.0: licence-name data used by the licence checker itself",
};

const COPYLEFT = /\b(MPL|GPL|LGPL|AGPL|EUPL|SSPL|CDDL|EPL|CC-BY-SA)\b/i;

function scan(kind) {
  const out = execFileSync(bin, ["--json", `--${kind}`, "--excludePrivatePackages"], { cwd: root, encoding: "utf8" });
  return Object.entries(JSON.parse(out)).map(([id, info]) => ({
    name: id.slice(0, id.lastIndexOf("@")),
    id,
    licence: String(info.licenses ?? "UNKNOWN").replace(/[()]/g, ""),
  }));
}

function exception(name) {
  for (const [key, why] of Object.entries(DEV_EXCEPTIONS)) {
    if (key.endsWith("-") ? name.startsWith(key) : name === key) return why;
  }
  return null;
}

let failed = 0;
const flagged = [];
for (const kind of ["production", "development"]) {
  for (const pkg of scan(kind)) {
    if (PERMISSIVE.has(pkg.licence)) continue;
    const why = kind === "development" ? exception(pkg.name) : null;
    if (why) {
      flagged.push(`${pkg.id} (${pkg.licence}) — ${why}`);
    } else {
      failed++;
      const note = COPYLEFT.test(pkg.licence) ? " [copyleft]" : "";
      console.error(`NOT ALLOWED (${kind}): ${pkg.id} is ${pkg.licence}${note}`);
    }
  }
}
for (const line of flagged) console.log(`flagged, build-time only: ${line}`);
if (failed > 0) {
  console.error(`${failed} package(s) with licences outside the policy`);
  process.exit(1);
}
console.log("npm licences OK: shipped packages are permissive; build-time exceptions are listed above");
