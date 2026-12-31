// Checks every PC tweak in scripts\tweaks.ps1 without running one: plain words (a short name, one line on what you get),
// a way to tell whether it is on, an exact undo, and that none switches off a Windows protection.
//   node scripts\test-tweaks.js
// It asks the script for its own list (-Describe: prints the definitions, reads and changes nothing) and reads its text.
const fs = require('fs'), path = require('path'), assert = require('assert'), { execFileSync } = require('child_process');
const file = path.join(__dirname, 'tweaks.ps1'), src = fs.readFileSync(file, 'utf8');
const describe = build => JSON.parse(execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', file, '-Describe', '-Build', build], { encoding: 'utf8' }).replace(/^﻿/, ''));
const { groups, tweaks } = describe('22631');
const body = name => { const m = src.match(new RegExp('\\nfunction ' + name + '\\([^\\n]*\\{\\n[\\s\\S]*?\\n\\}')); assert(m, 'no function ' + name); return m[0]; };
const [isOn, turnOn, turnBack, change] = ['IsOn', 'TurnOn', 'TurnBack', 'Change'].map(body);

const TECH = /HKCU|HKLM|registry|regedit|DWORD|\bGPU\b|\bCPU\b|MMCSS|\bDWM\b|hypervisor|kernel|scheduler|powercfg|bcdedit|\bservices?\b|\bAPI\b|\bHAGS\b|\bVBS\b/i;
// Defender, Windows Update, UAC, SmartScreen, the firewall, Memory Integrity and the layer it runs in, exploit protection
const GUARD = /Defender|WindowsUpdate|wuauserv|UsoSvc|EnableLUA|ConsentPrompt|SmartScreen|Firewall|mpssvc|DeviceGuard|HypervisorEnforced|SecurityHealth|Mitigation|Policies\\System/i;
const offered = tweaks.filter(t => !t.gone), ids = new Set();
assert(offered.length > 20, 'the list did not load');
for (const t of tweaks) {
  const why = m => `${t.id}: ${m}`;
  assert(/^[a-z0-9]+$/.test(t.id) && t.id !== 'all' && !ids.has(t.id), why('ids are plain, unique, and not "all" (that is Undo everything)')); ids.add(t.id);
  assert(groups.includes(t.group), why('unknown group'));
  assert(['safe', 'more'].includes(t.level) && ['', 'restart', 'signout'].includes(t.restart), why('level or restart'));
  // a plain name anyone understands
  assert(t.name && t.name.length <= 48 && !TECH.test(t.name), why('needs a short plain name'));
  // how the page tells whether it is on: registry values to compare, or its own check in IsOn
  assert(t.reg.length || t.kind, why('nothing to detect it by'));
  if (t.kind) for (const [fn, text] of [['IsOn', isOn], ['TurnOn', turnOn], ['TurnBack', turnBack]]) assert(text.includes(`-eq '${t.kind}'`), why(`${fn} does not know the kind "${t.kind}"`));
  // an exact undo: every value it writes is one fixed place, read and recorded before it is changed
  for (const r of t.reg) {
    assert(/^HK(CU|LM):\\[^*?]+$/.test(r.p) && r.n && r.v !== null && r.v !== '', why('a registry value needs a full path, a name and a value'));
    assert(!r.p.startsWith('HKLM') || t.admin, why('changes the whole PC, so it must be marked admin'));
  }
  if (t.gone) { assert(!t.rec && t.level === 'more', why('one no longer offered can only be undone')); continue; }
  // ONE line on what you get, and a shorter one on what it costs
  assert(t.gain && t.gain.length <= 120 && /[.]$/.test(t.gain) && !/\n/.test(t.gain) && !TECH.test(t.gain), why('needs one plain line saying what you get'));
  assert(t.cost.length <= 110 && !TECH.test(t.cost) && (!t.cost || /[.]$/.test(t.cost)), why('the cost line must be short and plain'));
  assert(t.detail, why('Details would be empty'));
  // safe = this user only; recommended = safe, costs nothing, and nothing to restart or sign out for
  assert(!t.admin || t.level === 'more', why('asks for administrator, so it belongs under More'));
  assert(!t.rec || (t.level === 'safe' && !t.cost && !t.restart), why('a recommended tweak must be safe and cost nothing'));
  // "Check my PC" never offers one that can lose work, nor one that says itself it may do nothing
  assert(!(t.fits || t.rec) || !/\blost\b|no effect/.test(t.cost), why('must not be picked by Check my PC'));
  // never a Windows protection
  assert(t.kind !== 'vbs' && !t.reg.some(r => GUARD.test(r.p + '\\' + r.n)), why('switches off a Windows protection'));
}
// Windows 10: the ones it has nothing for are undo-only there, every other one stays as it is on Windows 11, and each group still has a safe one
const ten = describe('19045').tweaks, only11 = ten.filter((t, i) => t.gone && !tweaks[i].gone);
assert.deepStrictEqual(only11.map(t => t.id).sort(), ['endtask', 'snapbar', 'startleft', 'startmost', 'startnew', 'startrecs', 'taskflash', 'widgets', 'windowedgames'], 'the wrong tweaks are hidden on Windows 10');
assert(only11.every(t => !t.rec && t.level === 'more') && ten.every((t, i) => t.id === tweaks[i].id && JSON.stringify(t.reg) === JSON.stringify(tweaks[i].reg)), 'Windows 10 must keep the same places to undo');
for (const g of groups) assert(ten.some(t => t.group === g && !t.gone && t.level === 'safe'), `the group "${g}" has no safe tweak on Windows 10`);
for (const g of groups) assert(offered.some(t => t.group === g && t.level === 'safe'), `the group "${g}" has no safe tweak`);
// the undo record is written before the first change, and holds what was there (had, old)
assert(turnOn.indexOf('$undo[$t.id] = $was') > 0 && turnOn.indexOf('$undo[$t.id] = $was') < turnOn.indexOf('SetVal $r.p $r.n $v'), 'TurnOn must record before it changes');
assert(/had = \(\$null -ne \$c\); old = \$c/.test(turnOn) && /\$w\.had\) \{ SetVal \$r\.p \$r\.n \$w\.old \}/.test(turnBack), 'undo must put back the recorded value');
// one no longer offered can't be switched on; "Undo everything" reaches the hub and means the recorded ones
assert(change.includes('if ($on -and $t.gone)'), 'a tweak no longer offered must be refused');
assert(src.includes("if ($Undo -eq 'all') { Mine }"), '-Undo all');
assert(/p\[1\]\.chars\(\)\.all\(\|c\| word\(c\)/.test(fs.readFileSync(path.join(__dirname, '..', 'app', 'src', 'hub', 'routes.rs'), 'utf8')), 'the hub route takes ids only');
console.log(`tweak checks passed (${offered.length} offered, ${tweaks.length - offered.length} undo-only)`);
