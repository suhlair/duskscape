// Writes THIRD-PARTY-NOTICES.txt: the licence of every library inside duskscape.exe, read from the copies cargo keeps. Run it after changing Cargo.toml: node scripts/make-notices.js
const fs = require('fs'), path = require('path'), os = require('os'), { execFileSync } = require('child_process');
const root = path.join(__dirname, '..'), home = os.homedir(), cargo = path.join(home, '.cargo', 'bin', 'cargo.exe');
const reg = path.join(home, '.cargo', 'registry', 'src'), src = fs.readdirSync(reg).map(d => path.join(reg, d));
const tree = execFileSync(cargo, ['tree', '--offline', '--locked', '--target', 'x86_64-pc-windows-gnu', '-e', 'normal', '--prefix', 'none', '--format', '{p}|{l}'], { cwd: path.join(root, 'app'), encoding: 'utf8' });
const crates = [...new Set(tree.split(/\r?\n/).map(l => l.replace(' (*)', '').replace(' (proc-macro)', '')).filter(l => l && !l.startsWith('duskscape ')))].sort();
const texts = new Map(), bare = [];
for (const c of crates) {
  const [p, lic] = c.split('|'), [name, v] = p.split(' '), dir = src.map(s => path.join(s, `${name}-${v.slice(1)}`)).find(d => fs.existsSync(d));
  if (!dir) throw new Error('not found: ' + p);
  let files = fs.readdirSync(dir).filter(f => /^(licen[sc]e|copying|copyright|notice|unlicense)/i.test(f) && fs.statSync(path.join(dir, f)).isFile());
  const mit = files.filter(f => /mit/i.test(f)); // (a choice of licences: MIT is taken; "AND" needs them all)
  if (mit.length && !/ AND /.test(lic)) files = files.filter(f => mit.includes(f) || /third|notice|copyright/i.test(f));
  if (!files.length) bare.push(`${name} ${v} (${lic})`);
  for (const f of files) { const t = fs.readFileSync(path.join(dir, f), 'utf8').replace(/\r/g, '').trim(); texts.set(t, [...(texts.get(t) || []), `${name} ${v} (${lic})`]); }
}
const doc = path.join(home, '.rustup', 'toolchains', 'stable-x86_64-pc-windows-gnu', 'share', 'doc'), line = '='.repeat(78);
const part = (t, b) => `${line}\n${t}\n${line}\n\n${b.trim()}\n\n`;
const out = 'What duskscape. is made with. Each part keeps its own licence, below.\n\n'
  + part('Oxanium (the font of the Neon style)', 'Copyright 2019 The Oxanium Project Authors. SIL Open Font License 1.1: see assets\\fonts\\Oxanium-OFL.txt.')
  + part('Six of the live wallpapers (app\\src\\glow.hlsl)', 'Halo, Strand, Ribbon, Molten, Petal and Nacre are from Afterglow by sharknado55, used with permission. https://github.com/sharknado55/afterglow')
  + part('Wooting RGB SDK (bin\\wooting-rgb-sdk64.dll, unchanged)', 'Copyright 2018 Wooting Technologies B.V. Mozilla Public License 2.0 (https://mozilla.org/MPL/2.0/). Its source: https://github.com/WootingKb/wooting-rgb-sdk. See vendor\\wooting\\README.txt.')
  + part('Lucide (the "gear" icon)', fs.readFileSync(path.join(root, 'assets', 'lucide-licence.txt'), 'utf8'))
  + part("Rust's standard library", 'Copyright (c) The Rust Project contributors. Used under the MIT licence. Its own parts: https://github.com/rust-lang/rust/blob/master/COPYRIGHT\n\n' + fs.readFileSync(path.join(doc, 'cargo', 'LICENSE-MIT'), 'utf8'))
  + part('MinGW-w64 and GCC runtime (linked into duskscape.exe by Rust)', 'From the MinGW-w64 project (https://www.mingw-w64.org) and GCC (https://gcc.gnu.org). GCC\'s part is under the GNU GPL version 3 with this exception:\n\n' + fs.readFileSync(path.join(doc, 'COPYING.RUNTIME'), 'utf8'))
  + (bare.length ? part('Libraries that ship no licence file of their own', bare.join('\n') + '\n\nMIT: https://opensource.org/license/mit    Apache 2.0: https://www.apache.org/licenses/LICENSE-2.0') : '')
  + [...texts].map(([t, who]) => part([...new Set(who)].join('\n'), t)).join('');
fs.writeFileSync(path.join(root, 'THIRD-PARTY-NOTICES.txt'), out.replace(/\r/g, '').replace(/\n/g, '\r\n'));
console.log(`${crates.length} libraries, ${texts.size} texts, without one: ${bare.join(', ') || 'none'}`);
