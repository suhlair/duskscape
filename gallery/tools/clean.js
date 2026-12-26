// Usage: node tools/clean.js OUTDIR [theme folder ...]
// Writes a freshly re-encoded copy of each theme (and screenshot) into OUTDIR\<name>\. Needs ffmpeg on PATH.
const fs = require('fs'), path = require('path'), os = require('os'), cp = require('child_process'), L = require('./lib');
const [out, ...rest] = process.argv.slice(2);
if (!out) { console.log('usage: node tools/clean.js OUTDIR [theme folder ...]'); process.exit(1); }
if (cp.spawnSync('ffmpeg', ['-version']).error) { console.log('ffmpeg was not found on PATH: install it first (nothing was cleaned)'); process.exit(1); }
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'duskscapegal-'));
// (mp4: this encoder only takes even sizes, so an odd last row or column goes)
const ARGS = { png: ['-frames:v', '1'], jpg: ['-frames:v', '1', '-q:v', '2'], gif: [], mp4: ['-an', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-vf', 'crop=trunc(iw/2)*2:trunc(ih/2)*2', '-movflags', '+faststart'] };
// bytes of any known type -> fresh bytes; target: png | jpg | gif | mp4
function recode(buf, target) {
  const i = path.join(tmp, 'in.bin'), o = path.join(tmp, 'out.' + target);
  fs.writeFileSync(i, buf); fs.rmSync(o, { force: true });
  const r = cp.spawnSync('ffmpeg', ['-y', '-v', 'error', '-i', i, '-map_metadata', '-1', ...ARGS[target], o], { encoding: 'utf8' });
  if (r.status !== 0 || !fs.existsSync(o)) throw new Error('ffmpeg failed: ' + (r.stderr || '').trim().split('\n')[0]);
  return fs.readFileSync(o);
}
const MIME = { png: 'image/png', jpg: 'image/jpeg', gif: 'image/gif', mp4: 'video/mp4' };
const fresh = (m, target) => ({ type: MIME[target], data: recode(Buffer.from(m.data, 'base64'), target).toString('base64') });
// a webp becomes a jpg (as a png a photo can grow past the limit), or a png when it says it has see-through parts: a flag in its header, for the big (VP8X) and the lossless (VP8L) kind
const seeThrough = b => ({ VP8X: b[20] & 0x10, VP8L: b[24] & 0x10 }[b.toString('latin1', 12, 16)]);
const sameKind = m => ({ 'image/png': 'png', 'image/jpeg': 'jpg', 'image/webp': seeThrough(Buffer.from(m.data.slice(0, 64), 'base64')) ? 'png' : 'jpg', 'image/gif': 'gif', 'video/mp4': 'mp4' }[m.type]);
let bad = 0;
for (const d of L.themeDirs(rest)) {
  const name = path.basename(d);
  try {
    const f = fs.readdirSync(d).find(x => x.endsWith('.duskscapetheme')), t = JSON.parse(fs.readFileSync(path.join(d, f), 'utf8'));
    for (const k of ['wallpaper', 'video', 'shot']) if (t[k]) t[k] = fresh(t[k], sameKind(t[k]));
    if (t.pictures) { // a webp's name changes with its kind: rename it in the pictures list, in every decor item that uses it and in the background's layers
      const np = {}, ren = {};
      for (const [k, m] of Object.entries(t.pictures)) {
        const tg = sameKind(m), nk = k.split('.')[0] + '.' + tg; ren[k] = nk; np[nk] = fresh(m, tg);
      }
      t.pictures = np;
      if (Array.isArray(t.decor)) t.decor.forEach(it => { if (it && ren[it.file]) it.file = ren[it.file]; });
      if (Array.isArray(t.wallLayers)) t.wallLayers = t.wallLayers.map(f => ren[f] || f);
    }
    const errs = L.checkTheme(t);
    if (errs.length) throw new Error(errs[0]);
    const od = path.join(out, name); fs.mkdirSync(od, { recursive: true });
    fs.writeFileSync(path.join(od, name + '.duskscapetheme'), JSON.stringify(t, null, 2));
    const s = fs.readdirSync(d).find(x => /\.(png|jpe?g)$/i.test(x)), sb = fs.readFileSync(path.join(d, s));
    const st = /\.png$/i.test(s) ? 'png' : 'jpg';
    fs.writeFileSync(path.join(od, 'screenshot.' + st), recode(sb, st));
    console.log('cleaned ' + name);
  } catch (e) { bad++; console.log(`FAIL ${name}: ${e.message}`); }
}
fs.rmSync(tmp, { recursive: true, force: true });
process.exit(bad ? 1 : 0);
