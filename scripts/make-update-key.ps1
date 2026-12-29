# Once only: makes the secret key that stamps your updates, straight onto your USB stick, and puts its public half in app\src\hub\update-key.txt (that half is no secret).
#   powershell -ExecutionPolicy Bypass -File scripts\make-update-key.ps1 -Drive E
# Never copy duskscape-update.key to this PC or send it to anyone: who has it can make updates. Copy it to a second stick and keep that one somewhere else.
# To change the key later: the same with -Replace. Keep the old key: stamp-update.ps1 signs with both, so older copies can still update with the button.
# (An old key that was stolen: don't sign with it any more, and tell everybody to update by hand once.)
param([Parameter(Mandatory = $true)][string]$Drive, [switch]$Replace)
$ErrorActionPreference = 'Stop'
trap { Write-Host $_.Exception.Message -ForegroundColor Red; exit 1 }   # (the sentence alone, not PowerShell's five lines round it)
$pub = Join-Path (Split-Path $PSScriptRoot -Parent) 'app\src\hub\update-key.txt'
$d = New-Object IO.DriveInfo ($Drive.Substring(0, 1))
if (-not $d.IsReady) { throw "There is no stick at $($d.Name)" }
if ($d.Name -eq "$env:SystemDrive\") { throw 'That is Windows'' own drive. The key belongs on a USB stick.' }
if ($d.DriveType -ne 'Removable') { Write-Warning "Windows does not call $($d.Name) a USB stick. Go on only if it is one you can unplug." ; if ((Read-Host 'Type yes to go on') -ne 'yes') { 'Stopped: no key was made.'; return } }
$file = Join-Path $d.Name 'duskscape-update.key'
if ($Replace) { $file = Join-Path $d.Name "duskscape-update-$(Get-Date -Format 'yyyyMMdd-HHmmss').key" }   # (a name of its own on every stick, so copying it never lands on the old key)
if (Test-Path -LiteralPath $file) { throw "$file is there already. It is not overwritten: without it no copy out there takes your updates. (If app\src\hub\update-key.txt is empty: copy the THIRD line of that file into it. The second is the secret.)" }
if ([IO.File]::ReadAllText($pub).Trim() -and -not $Replace) { throw 'duskscape. already has a key. To change it, run this again with -Replace, and keep the old key for stamping too.' }
$hex = { param([byte[]]$b) -join ($b | ForEach-Object { $_.ToString('x2') }) }
$k = [Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve]::CreateFromFriendlyName('nistP256'))
$p = $k.ExportParameters($true)
[IO.File]::WriteAllText($file, "duskscape update key: secret, never share or upload`n$(& $hex $p.D)`n$(& $hex $p.Q.X)$(& $hex $p.Q.Y)`n")
[IO.File]::WriteAllText($pub, "$(& $hex $p.Q.X)$(& $hex $p.Q.Y)`n")
"The secret key is on the stick: $file"
"Copy that file to a second stick now, then unplug both. Then duskscape. is built again, so the new key is inside it."
if ($Replace) { "Keep the old key too. Have both plugged in when you stamp an update, or older copies can't update with the button." }
