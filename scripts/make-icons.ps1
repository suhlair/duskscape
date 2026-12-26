# Pulls each app's real icon out of Windows and saves it to data\icons\<id>.png.
# Run again after adding an app to config\apps.json (right-click > Run with PowerShell).
#   make-icons.ps1 -One <thing> -Out <file.png>   does just one (the hub uses this when you pin an app)
param([string]$One, [string]$Out)
. "$PSScriptRoot\icon-lib.ps1"
if ($One) { [HubIcon]::Save($One, $Out, 128, $false); return }
if (-not (Test-Path -LiteralPath "$PSScriptRoot\..\config\apps.json")) { return }   # a fresh copy: duskscape. makes it the first time it starts
$cfg = Get-Content -LiteralPath "$PSScriptRoot\..\config\apps.json" -Raw -Encoding UTF8 | ConvertFrom-Json
New-Item -ItemType Directory -Force "$PSScriptRoot\..\data\icons" | Out-Null
foreach ($a in @($cfg.apps) + @($cfg.games)) {
  $src = if ($a.icon) { $a.icon } else { $a.run }   # games launched by a link name a file to borrow the icon from
  $p = if ($src -match '^shell:') { $src } else { [Environment]::ExpandEnvironmentVariables($src) }
  try { [HubIcon]::Save($p, "$PSScriptRoot\..\data\icons\$($a.id).png", 128, $false); "ok   $($a.id)" }
  catch { "FAIL $($a.id): $($_.Exception.Message)" }
}
