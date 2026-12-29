# Makes release\duskscape-setup.exe: duskscape.exe with the other files duskscape. needs on its end (no source code, no work notes, never data\). Opened, it installs
# itself (app\src\ninstall.rs, which says how the end is laid out).
# Refuses to when a file is missing or a personal or private word is in one. Run from anywhere: powershell -File scripts\make-release.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$files = 'LICENSE', 'THIRD-PARTY-NOTICES.txt', 'What duskscape. touches.txt', 'Make your own theme.txt',
  'bin/wooting-rgb-sdk64.dll', 'config/apps.default.json', 'themes/example.duskscapetheme',
  'scripts/search.ps1', 'scripts/tweaks.ps1', 'scripts/make-icons.ps1', 'scripts/icon-lib.ps1',
  'assets/duskscape.ico', 'assets/fonts/Oxanium-OFL.txt', 'vendor/wooting/README.txt'   # (the last two: the licences of the font and the Wooting library)
# the whole looks on Customize > Themes (READY in npages.rs), each with its picture; "example" is only for the online gallery
$files += Get-ChildItem gallery\themes -Directory | Where-Object { $_.Name -ne 'example' } | ForEach-Object { "gallery/themes/$($_.Name)/theme.duskscapetheme"; "gallery/themes/$($_.Name)/screenshot.jpg" }
$files += 'blade', 'minimal', 'pixel', 'glass' | ForEach-Object { $p = $_; Get-ChildItem "cursors\$p" | ForEach-Object { "cursors/$p/$($_.Name)" } }   # the mouse cursors (app\src\hub\cursors.rs)
$private = ([regex]::Escape($env:USERNAME), 'claude\.com', 'CLAUDE\.md', 'Co-Authored-By', 'owner-notes') -join '|'
foreach ($f in @('bin/duskscape.exe') + $files) {
  if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { throw "$f is missing" }
  $b = [IO.File]::ReadAllBytes("$root\$f")
  # (as plain text and as Windows' two-byte text, from an even and an odd start)
  $texts = [Text.Encoding]::ASCII.GetString($b), [Text.Encoding]::Unicode.GetString($b), [Text.Encoding]::Unicode.GetString($b, 1, $b.Length - 1)
  foreach ($t in $texts) { $m = [regex]::Match($t, $private, 'IgnoreCase'); if ($m.Success) { throw "$f holds the private word '$($m.Value)': not packed" } }
}
if (-not (Get-Item bin\duskscape.exe).VersionInfo.FileVersion) { throw 'bin\duskscape.exe has no version and icon: run app\stamp-icon.ps1 first' }
New-Item -ItemType Directory -Force release | Out-Null
$out = Join-Path $root 'release\duskscape-setup.exe'
$m = New-Object IO.MemoryStream
$add = { param([byte[]]$b) $m.Write($b, 0, $b.Length) }
$exe = [IO.File]::ReadAllBytes("$root\bin\duskscape.exe"); & $add $exe
$ver = [regex]::Match([IO.File]::ReadAllText("$root\app\Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value
if (-not [Text.Encoding]::ASCII.GetString($exe).Contains('duskscape set1') -or -not (Get-Item bin\duskscape.exe).VersionInfo.FileVersion.StartsWith($ver)) { throw "bin\duskscape.exe is an older build than the code (no setup in it, or not version $ver): build it, then copy it there" }
$list = ''
foreach ($f in $files) { $b = [IO.File]::ReadAllBytes("$root\$f"); & $add $b; $list += "$($b.Length) $($f.Replace('/', '\'))`n" }
$b = [Text.Encoding]::UTF8.GetBytes($list); & $add $b
$sum = [Security.Cryptography.MD5]::Create().ComputeHash($m.ToArray())
& $add $sum; & $add ([BitConverter]::GetBytes([uint32]$b.Length)); & $add ([BitConverter]::GetBytes([uint64]$exe.Length)); & $add ([Text.Encoding]::ASCII.GetBytes("duskscape set1`r`n"))
[IO.File]::WriteAllBytes($out, $m.ToArray())
"{0}: {1:N1} MB, {2} files, SHA-256 {3}" -f $out, ((Get-Item $out).Length / 1MB), ($files.Count + 1), (Get-FileHash $out).Hash
