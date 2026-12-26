// Usage: node tools/site.js [SITEDIR]   (default: site\)
// Reads SITEDIR\themes\<name>\ (cleaned themes from clean.js) and writes SITEDIR\index.html + style.css.
const fs = require('fs'), path = require('path');
const site = path.resolve(process.argv[2] || path.join(__dirname, '..', 'site'));
const tpl = path.join(__dirname, '..', 'site-template');
const esc = s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const td = path.join(site, 'themes');
const cards = (fs.existsSync(td) ? fs.readdirSync(td) : []).sort().map(n => {
  const d = path.join(td, n), file = n + '.duskscapetheme', shot = fs.readdirSync(d).find(x => /^screenshot\./.test(x));
  const t = JSON.parse(fs.readFileSync(path.join(d, file), 'utf8')), mb = (fs.statSync(path.join(d, file)).size / 1048576);
  return `<article><img src="themes/${n}/${shot}" alt="${esc(t.name || n)}" loading="lazy"><h2>${esc(t.name || n)}</h2><p>by ${esc(t.author || 'unknown')} · ${mb < 0.1 ? '<0.1' : mb.toFixed(1)} MB</p><a href="themes/${n}/${file}" download>Download</a></article>`;
}).join('\n');
fs.mkdirSync(site, { recursive: true });
// (a function below: in plain text "$&" or "$$" in a theme's name would mean something to replace)
fs.writeFileSync(path.join(site, 'index.html'), fs.readFileSync(path.join(tpl, 'index.html'), 'utf8').replace('{{CARDS}}', () => cards || '<p>No themes yet.</p>'));
fs.copyFileSync(path.join(tpl, 'style.css'), path.join(site, 'style.css'));
console.log('site written: ' + path.join(site, 'index.html'));
