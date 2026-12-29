# At a release, after make-release.ps1, with the stick plugged in: makes release\duskscape-update.txt, the stamp the Update button checks (app\src\hub\update.rs).
#   powershell -ExecutionPolicy Bypass -File scripts\stamp-update.ps1
# Upload it to the release beside duskscape-setup.exe. The key is read from the stick and never written anywhere.
# After a change of key it signs with every key it finds (duskscape-update*.key), so copies that only know the old one take the update too. Have both plugged in.
param([string[]]$Key, [string]$Setup, [string]$Public, [string]$Version)   # (all four: only for the test of this script)
$ErrorActionPreference = 'Stop'
trap { Write-Host $_.Exception.Message -ForegroundColor Red; exit 1 }   # (the sentence alone, not PowerShell's five lines round it)
$root = Split-Path $PSScriptRoot -Parent
if (-not $Setup) { $Setup = "$root\release\duskscape-setup.exe" }
if (-not $Public) { $Public = "$root\app\src\hub\update-key.txt" }
if (-not $Key) { $Key = [IO.DriveInfo]::GetDrives() | Where-Object { $_.IsReady } | ForEach-Object { Get-ChildItem "$($_.Name)duskscape-update*.key" -File -ErrorAction SilentlyContinue } | ForEach-Object { $_.FullName } }
if (-not $Key) { throw 'Plug in the stick with duskscape-update.key first.' }
$bytes = { param([string]$h) , [byte[]](0..($h.Length / 2 - 1) | ForEach-Object { [Convert]::ToByte($h.Substring($_ * 2, 2), 16) }) }
$hex = { param([byte[]]$b) -join ($b | ForEach-Object { $_.ToString('x2') }) }
$pub = [IO.File]::ReadAllText($Public).Trim()
$keys = @{}   # (public half: secret half. A copy of the same key counts once)
foreach ($f in $Key) { $l = [IO.File]::ReadAllLines($f); if ($l.Count -lt 3 -or $l[1].Length -ne 64 -or $l[2].Length -ne 128) { throw "$f is not a whole key" }; $keys[$l[2]] = $l[1], $f }
if (-not $keys.ContainsKey($pub)) { throw 'The key inside duskscape. is not on the stick.' }
$file = [IO.File]::ReadAllBytes($Setup)
if (-not $Version) {
  # (the setup file is this version, and has this key's public half in it, or nobody could update from it later)
  $Version = [regex]::Match([IO.File]::ReadAllText("$root\app\Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value
  if (-not (Get-Item $Setup).VersionInfo.FileVersion.StartsWith($Version)) { throw "The setup file is not version ${Version}: run make-release.ps1 again." }
  if (-not [Text.Encoding]::ASCII.GetString($file).Contains($pub)) { throw 'The setup file was built without your key: build, then run make-release.ps1 again.' }
}
$sha = [Security.Cryptography.SHA256]::Create()
$text = "duskscape update 1`nversion $Version`nsize $($file.Length)`nsha256 $(& $hex $sha.ComputeHash($file))`n"
$sum = $sha.ComputeHash([Text.Encoding]::ASCII.GetBytes($text)); $signed = ''
foreach ($half in $keys.Keys) {
  try {
  $p = New-Object Security.Cryptography.ECParameters
  $p.Curve = [Security.Cryptography.ECCurve]::CreateFromFriendlyName('nistP256'); $p.D = & $bytes $keys[$half][0]
  $q = New-Object Security.Cryptography.ECPoint; $q.X = & $bytes $half.Substring(0, 64); $q.Y = & $bytes $half.Substring(64); $p.Q = $q
  $k = [Security.Cryptography.ECDsa]::Create($p); $sig = $k.SignHash($sum)
  } catch { throw "$($keys[$half][1]) is damaged: use your other copy of it" }
  if (-not $k.VerifyHash($sum, $sig)) { throw 'The stamp did not check out. Try again.' }
  $signed += "signature $(& $hex $sig)`n"
}
$out = Join-Path (Split-Path $Setup) 'duskscape-update.txt'
[IO.File]::WriteAllText($out, ($text + $signed))
"${out}: version $Version, signed with $($keys.Count) key(s). Upload it beside duskscape-setup.exe, and unplug the stick."
if ($keys.Count -eq 1) { 'Changed your key before? Then plug in the old one too and run this again, or older copies cannot update with the button.' }
