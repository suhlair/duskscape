// Shared checks for check.js and clean.js. Node only, no npm packages.
const fs = require('fs'), path = require('path'), cp = require('child_process');
const MB = 1 << 20;
// Copied from app\src\hub\look.rs, THEME_KNOWN (a test there fails when one is missing here).
const KNOWN = ["duskscapeTheme", "perchTheme", "name", "author", "accent", "bg", "style", "layout", "tileSize", "nav", "queueStyle", "coverDetail", "gamesView", "homeGames", "clock24", "coverBright", "hiddenSections", "blankParts", "looks", "styles", "decor", "wallpaper", "barLook", "barSearch", "barTint", "barSee", "wallAsciiVivid", "wallVivid", "wallpaperNote", "neonPair", "wallMotion", "wallBeat", "wallDust", "wallRings", "wallRingShape", "wallRingIdle", "wallRingVoice", "wallFps", "wallSize", "wallFit", "wallDim", "wallSpeed", "wallLayers", "wallAscii", "wallAsciiSize", "wallInk", "wallInkCols", "wallLive", "wallLiveCols", "wallLiveBeat", "video", "pictures", "shot"];
const TYPES = { 'image/png': 'png', 'image/jpeg': 'jpg', 'image/webp': 'webp', 'image/gif': 'gif', 'video/mp4': 'mp4' };
const FIELDS = { // field: [allowed types, max MB]
  wallpaper: [['image/png', 'image/jpeg', 'image/webp'], 8], video: [['video/mp4', 'image/gif'], 30],
  shot: [['image/png', 'image/jpeg'], 2] };
const PIC_TYPES = ['image/png', 'image/jpeg', 'image/webp', 'image/gif'];
const PIC_KEY = /^[0-9a-f]{10}\.(png|jpg|webp|gif)$/;
const sigOk = (type, b) => ({
  'image/png': () => b.subarray(0, 4).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47])),
  'image/jpeg': () => b.subarray(0, 3).equals(Buffer.from([0xff, 0xd8, 0xff])),
  'image/webp': () => b.subarray(0, 4).toString('latin1') === 'RIFF' && b.subarray(8, 12).toString('latin1') === 'WEBP',
  'image/gif': () => ['GIF87a', 'GIF89a'].includes(b.subarray(0, 6).toString('latin1')),
  'video/mp4': () => b.subarray(4, 8).toString('latin1') === 'ftyp' }[type]());
const typeOfBytes = b => Object.keys(TYPES).find(t => sigOk(t, b));

// one media object { type, data }: returns an error string or null
function checkMedia(name, m, types, maxMB) {
  if (!m || typeof m !== 'object' || typeof m.type !== 'string' || typeof m.data !== 'string' || Object.keys(m).some(k => k !== 'type' && k !== 'data')) return `"${name}" must be { "type", "data" }`;
  if (!types.includes(m.type)) return `"${name}" has type ${m.type}, allowed: ${types.join(', ')}`;
  if (!/^[A-Za-z0-9+/]*={0,2}$/.test(m.data) || m.data.length % 4) return `"${name}" data is not valid base64`;
  const b = Buffer.from(m.data, 'base64');
  if (!b.length) return `"${name}" is empty`;
  if (b.length > maxMB * MB) return `"${name}" is ${(b.length / MB).toFixed(1)} MB, the limit is ${maxMB} MB`;
  if (!sigOk(m.type, b)) return `"${name}" is not really a ${m.type} file (wrong signature)`;
  return null;
}

// a parsed theme: list of problems
function checkTheme(t) {
  const errs = [];
  if (!t || typeof t !== 'object' || Array.isArray(t)) return ['the file is not a JSON object'];
  if (t.duskscapeTheme !== 1) errs.push('needs "duskscapeTheme": 1');
  for (const k of Object.keys(t)) {
    if (/font/i.test(k)) errs.push(`"${k}": fonts are not allowed in gallery themes`);
    else if (!KNOWN.includes(k)) errs.push(`"${k}" is not something a theme can set`);
  }
  for (const [k, [types, mb]] of Object.entries(FIELDS)) if (k in t && !(k === 'wallpaper' && t[k] === '')) { const e = checkMedia(k, t[k], types, mb); if (e) errs.push(e); }   // ("" = no wallpaper, as duskscape. reads it)
  if ('pictures' in t) {
    const p = t.pictures;
    if (!p || typeof p !== 'object' || Array.isArray(p)) errs.push('"pictures" must be an object');
    else {
      const keys = Object.keys(p);
      if (keys.length > 20) errs.push(`"pictures" has ${keys.length} entries, the limit is 20`);
      for (const k of keys) {
        if (!PIC_KEY.test(k)) { errs.push(`picture name "${k}" must be 10 lowercase hex characters + .png/.jpg/.webp/.gif`); continue; }
        const e = checkMedia('pictures.' + k, p[k], PIC_TYPES, 8);
        if (e) errs.push(e);
        else if (TYPES[p[k].type] !== k.split('.')[1]) errs.push(`picture "${k}" has type ${p[k].type}, which does not match its name`);
      }
    }
  }
  return errs;
}

// a theme folder: list of problems (files, sizes, then the theme itself)
function checkFolder(dir, duskscape) {
  const errs = [], name = path.basename(dir);
  if (!/^[a-z0-9-]{1,40}$/.test(name)) errs.push('folder name must be 1-40 characters of a-z, 0-9 and -');
  const files = fs.readdirSync(dir);
  const themes = files.filter(f => f.endsWith('.duskscapetheme'));
  const shots = files.filter(f => /\.(png|jpe?g)$/i.test(f));
  if (themes.length !== 1) errs.push(`needs exactly one .duskscapetheme file (found ${themes.length})`);
  if (shots.length !== 1) errs.push(`needs exactly one screenshot .png or .jpg (found ${shots.length})`);
  if (files.length !== themes.length + shots.length) errs.push('only the theme file and the screenshot may be in the folder');
  if (shots.length === 1) {
    const f = path.join(dir, shots[0]), b = fs.readFileSync(f), isPng = /\.png$/i.test(shots[0]);
    if (b.length > 2 * MB) errs.push(`screenshot is ${(b.length / MB).toFixed(1)} MB, the limit is 2 MB`);
    if (!sigOk(isPng ? 'image/png' : 'image/jpeg', b)) errs.push('screenshot is not really a ' + (isPng ? 'PNG' : 'JPEG'));
  }
  if (themes.length === 1) {
    const f = path.join(dir, themes[0]), size = fs.statSync(f).size;
    if (size > 64 * MB) errs.push(`theme file is ${(size / MB).toFixed(1)} MB, the limit is 64 MB`);
    else {
      let t; try { t = JSON.parse(fs.readFileSync(f, 'utf8')); } catch (e) { errs.push('theme file is not valid JSON: ' + e.message); }
      if (t !== undefined) errs.push(...checkTheme(t));
      if (!errs.length && duskscape && fs.existsSync(duskscape)) {
        const r = cp.spawnSync(duskscape, ['--check-theme', f], { encoding: 'utf8' });
        if (r.status !== 0) errs.push((r.stdout || r.stderr || 'duskscape.exe refused the theme').trim().split('\n')[0]);
      }
    }
  }
  return errs;
}

const root = path.join(__dirname, '..');
const themeDirs = args => (args.length ? args : (fs.existsSync(path.join(root, 'themes')) ? fs.readdirSync(path.join(root, 'themes')).map(d => path.join(root, 'themes', d)) : []))
  .map(d => path.resolve(d)).filter(d => fs.statSync(d).isDirectory());
const duskscapeExe = path.join(__dirname, 'duskscape.exe');
module.exports = { MB, KNOWN, TYPES, sigOk, typeOfBytes, checkTheme, checkFolder, themeDirs, duskscapeExe, PIC_KEY };
