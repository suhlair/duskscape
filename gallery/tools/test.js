// node tools/test.js: the good example must pass and every folder in tools\test\ must be refused.
const fs = require('fs'), path = require('path'), L = require('./lib');
const want = { 'bad-sig': 'signature', 'too-many': 'limit is 20', unknown: 'not something a theme can set', font: 'fonts are not allowed' };
let bad = 0;
const eg = L.checkFolder(path.join(__dirname, '..', 'themes', 'example'));
if (eg.length) { bad++; console.log('FAIL example should pass:', eg); } else console.log('ok example passes');
for (const [d, s] of Object.entries(want)) {
  const e = L.checkFolder(path.join(__dirname, 'test', d)).join(' | ');
  if (e.includes(s)) console.log(`ok ${d} refused: ${e}`); else { bad++; console.log(`FAIL ${d}: expected "${s}", got "${e}"`); }
}
process.exit(bad ? 1 : 0);
