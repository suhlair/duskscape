# Pulls each app's real icon out of Windows and saves it to data\icons\<id>.png.
# Run again after adding an app to config\apps.json (right-click > Run with PowerShell).
#   make-icons.ps1 -One <thing> -Out <file.png>   does just one (the hub uses this when you pin an app)
#   make-icons.ps1 -Repair   takes the grey box off the icons already saved (the hub does this once)
param([string]$One, [string]$Out, [switch]$Repair)
. "$PSScriptRoot\icon-lib.ps1"
if ($One) { [HubIcon]::Save($One, $Out, 128, $false); return }
if ($Repair) {
  foreach ($f in Get-ChildItem "$PSScriptRoot\..\data\icons\*.png") {
    try {
      $b = New-Object Drawing.Bitmap (New-Object IO.MemoryStream (, [IO.File]::ReadAllBytes($f.FullName)))
      $s = if ($b.Width -le 128) { [HubIcon]::Unbox($b) }; if ($s) { $s.Save("$($f.FullName).tmp"); $s.Dispose(); Move-Item -LiteralPath "$($f.FullName).tmp" $f.FullName -Force; $f.Name }
      $b.Dispose()
    } catch {}   # (being written, or no picture: left as it is)
  }
  return
}
if (-not (Test-Path -LiteralPath "$PSScriptRoot\..\config\apps.json")) { return }   # a fresh copy: duskscape. makes it the first time it starts
$cfg = Get-Content -LiteralPath "$PSScriptRoot\..\config\apps.json" -Raw -Encoding UTF8 | ConvertFrom-Json
New-Item -ItemType Directory -Force "$PSScriptRoot\..\data\icons" | Out-Null
foreach ($a in @($cfg.apps) + @($cfg.games)) {
  $src = if ($a.icon) { $a.icon } else { $a.run }   # games launched by a link name a file to borrow the icon from
  $p = if ($src -match '^shell:') { $src } else { [Environment]::ExpandEnvironmentVariables($src) }
  try { [HubIcon]::Save($p, "$PSScriptRoot\..\data\icons\$($a.id).png", 128, $false); "ok   $($a.id)" }
  catch { "FAIL $($a.id): $($_.Exception.Message)" }
}
