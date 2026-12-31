# Shared by make-icons.ps1 and search.ps1: gets the picture Windows shows for any file, shortcut, folder or app.
#   [HubIcon]::Save(thing, out.png, size, $false)   its icon
#   [HubIcon]::Save(thing, out.png, size, $true)    a preview if Windows has one (photos, videos, PDFs ...), else the icon
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices;
public static class HubIcon {
  [ComImport, Guid("bcc18b79-ba16-442f-80c4-8a59c30c463b"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IShellItemImageFactory { void GetImage(SIZE size, int flags, out IntPtr phbm); }
  [StructLayout(LayoutKind.Sequential)] struct SIZE { public int cx, cy; }
  [StructLayout(LayoutKind.Sequential)] struct BITMAP { public int bmType, bmWidth, bmHeight, bmWidthBytes; public short bmPlanes, bmBitsPixel; public IntPtr bmBits; }
  [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)]
  static extern void SHCreateItemFromParsingName(string path, IntPtr pbc, ref Guid riid, out IShellItemImageFactory ppv);
  [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr h);
  [DllImport("gdi32.dll")] static extern int GetObject(IntPtr h, int c, out BITMAP b);
  public static void Save(string path, string png, int px, bool preview) {
    // Windows 10 puts a Store app's picture on a coloured square, and above 48 often a tiny one in the middle of it
    if (px > 48 && Environment.OSVersion.Version.Build < 22000 && path.StartsWith(@"shell:AppsFolder\") && path.Contains("!")) px = 48;
    Guid g = typeof(IShellItemImageFactory).GUID; IShellItemImageFactory f; IntPtr h;
    SHCreateItemFromParsingName(path, IntPtr.Zero, ref g, out f);
    f.GetImage(new SIZE { cx = px, cy = px }, preview ? 0 : 0x4 /* icon only */, out h);
    try {
      // Image.FromHbitmap would drop transparency (black box behind the icon), so read the raw pixels instead.
      BITMAP b; GetObject(h, Marshal.SizeOf(typeof(BITMAP)), out b);
      using (Bitmap a = new Bitmap(b.bmWidth, b.bmHeight, b.bmWidthBytes, PixelFormat.Format32bppPArgb, b.bmBits))
      using (Bitmap copy = new Bitmap(a)) {
        copy.RotateFlip(RotateFlipType.RotateNoneFlipY);   // Windows stores these pixels bottom row first
        copy.Save(png, ImageFormat.Png);
      }
    } finally { DeleteObject(h); }
  }
}
'@
