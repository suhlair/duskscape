# Turns a square picture into the app's icon files:
#   ..\assets\duskscape.ico      the icon for the app file and the shortcuts
#   icon.rgba         64x64 raw pixels that main.rs puts on the window / taskbar
# Usage:  make-app-icon.ps1 -Picture C:\path\to\picture.png [-Small C:\path\to\simpler.png]
#   -Small is used for the 16 and 24 sizes, where fine detail blurs away.
#   duskscape.'s own logo: ..\assets\duskscape-logo.svg and duskscape-logo-small.svg, each saved as a 1024x1024 see-through PNG first
param([Parameter(Mandatory)][string]$Picture, [string]$Small = $Picture)
Add-Type -AssemblyName System.Drawing
$big = [System.Drawing.Image]::FromFile($Picture); $tiny = [System.Drawing.Image]::FromFile($Small)

function Render([int]$size) {
  $src = if ($size -le 24) { $tiny } else { $big }
  $bmp = New-Object System.Drawing.Bitmap $size, $size, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = 'AntiAlias'; $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'
  # round the corners so the grey outside the picture's rounded square becomes see-through
  $r = [single]($size * 0.36); $s = [single]$size
  $path = New-Object System.Drawing.Drawing2D.GraphicsPath
  $path.AddArc(0, 0, $r, $r, 180, 90); $path.AddArc($s - $r, 0, $r, $r, 270, 90)
  $path.AddArc($s - $r, $s - $r, $r, $r, 0, 90); $path.AddArc(0, $s - $r, $r, $r, 90, 90); $path.CloseFigure()
  $g.SetClip($path); $g.DrawImage($src, 0, 0, $size, $size); $g.Dispose()
  $bmp
}

# .ico = small header + one PNG per size
$sizes = 16, 24, 32, 48, 64, 128, 256
$pngs = foreach ($n in $sizes) { $b = Render $n; $ms = New-Object IO.MemoryStream; $b.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png); $b.Dispose(); , $ms.ToArray() }
$out = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter $out
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
  $w.Write([byte]($sizes[$i] % 256)); $w.Write([byte]($sizes[$i] % 256)); $w.Write([byte]0); $w.Write([byte]0)   # 256 is written as 0
  $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$pngs[$i].Length); $w.Write([uint32]$offset); $offset += $pngs[$i].Length
}
foreach ($p in $pngs) { $w.Write($p) }
[IO.File]::WriteAllBytes((Join-Path $PSScriptRoot '..\assets\duskscape.ico'), $out.ToArray())

# raw pixels for the window icon (red, green, blue, alpha per pixel)
$b = Render 64; $raw = New-Object byte[] (64 * 64 * 4); $k = 0
for ($y = 0; $y -lt 64; $y++) { for ($x = 0; $x -lt 64; $x++) { $c = $b.GetPixel($x, $y); $raw[$k++] = $c.R; $raw[$k++] = $c.G; $raw[$k++] = $c.B; $raw[$k++] = $c.A } }
[IO.File]::WriteAllBytes((Join-Path $PSScriptRoot 'icon.rgba'), $raw)
(Render 256).Save((Join-Path $PSScriptRoot 'icon-preview.png'))
"made duskscape.ico ($($out.Length) bytes) and icon.rgba"
