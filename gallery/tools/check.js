// Usage: node tools/check.js [theme folder ...]   (no folders = every folder under themes\)
// It also runs duskscape.'s own check (tools\duskscape.exe --check-theme) on each theme. Without duskscape.exe: a note on your PC, a failure on GitHub.
const fs = require('fs'), path = require('path'), L = require('./lib');
const dirs = L.themeDirs(process.argv.slice(2));
if (!dirs.length) { console.log('no theme folders to check'); process.exit(0); }
if (!fs.existsSync(L.duskscapeExe)) {
  if (process.env.CI) { console.log('FAIL: tools\\duskscape.exe is missing, so nothing checked the colours, layouts and names (README, "For the owner", step 2)'); process.exit(1); }
  console.log('note: tools\\duskscape.exe not found, skipping the duskscape. check');
}
let bad = 0;
for (const d of dirs) {
  const errs = L.checkFolder(d, L.duskscapeExe);
  if (errs.length) { bad++; errs.forEach(e => console.log(`FAIL ${path.basename(d)}: ${e}`)); } else console.log(`ok   ${path.basename(d)}`);
}
process.exit(bad ? 1 : 0);
