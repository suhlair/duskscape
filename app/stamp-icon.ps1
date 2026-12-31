# Puts an .ico file inside an .exe, so the app shows that icon in File Explorer and Task Manager, and its name and version
# (Properties > Details; the version is the one in Cargo.toml). Also which of Windows' two ways of handing out memory it runs with.
# Usage: stamp-icon.ps1 -Exe ..\bin\duskscape.exe -Ico ..\assets\duskscape.ico
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Ico)
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Text; using System.Runtime.InteropServices;
public static class Stamp {
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr BeginUpdateResource(string file, bool deleteExisting);
  [DllImport("kernel32.dll", SetLastError = true)] static extern bool UpdateResource(IntPtr h, IntPtr type, IntPtr name, ushort lang, byte[] data, int size);
  [DllImport("kernel32.dll", SetLastError = true)] static extern bool EndUpdateResource(IntPtr h, bool discard);
  // one entry of a version record: its length, its value's length, 1 for text, its name, its value, then the entries inside it (each on a multiple of 4)
  static byte[] Node(string key, byte[] value, bool text, params byte[][] inside) {
    var m = new MemoryStream(); Action pad = () => { while (m.Length % 4 != 0) m.WriteByte(0); };
    m.Write(new byte[2], 0, 2); m.Write(BitConverter.GetBytes((ushort)(text ? value.Length / 2 : value.Length)), 0, 2); m.Write(BitConverter.GetBytes((ushort)(text ? 1 : 0)), 0, 2);
    byte[] k = Encoding.Unicode.GetBytes(key + "\0"); m.Write(k, 0, k.Length); pad(); m.Write(value, 0, value.Length);
    foreach (byte[] c in inside) { pad(); m.Write(c, 0, c.Length); }
    byte[] r = m.ToArray(); BitConverter.GetBytes((ushort)r.Length).CopyTo(r, 0); return r;
  }
  static byte[] Text(string key, string v) { return Node(key, Encoding.Unicode.GetBytes(v + "\0"), true); }
  static byte[] Record(string v) {
    Version n = new Version(v); int hi = n.Major << 16 | n.Minor, lo = n.Build << 16; var f = new MemoryStream();
    foreach (int x in new int[] { unchecked((int)0xFEEF04BD), 0x10000, hi, lo, hi, lo, 0x3F, 0, 0x40004, 1, 0, 0, 0 }) f.Write(BitConverter.GetBytes(x), 0, 4);
    byte[] none = new byte[0];
    return Node("VS_VERSION_INFO", f.ToArray(), false,
      Node("StringFileInfo", none, true, Node("040904B0", none, true, Text("CompanyName", "suhlair"), Text("FileDescription", "duskscape."), Text("FileVersion", v), Text("InternalName", "duskscape"), Text("OriginalFilename", "duskscape.exe"), Text("ProductName", "duskscape."), Text("ProductVersion", v))),
      Node("VarFileInfo", none, true, Node("Translation", new byte[] { 9, 4, 0xB0, 4 }, false)));
  }
  public static void Run(string exe, string ico, string version) {
    byte[] f = File.ReadAllBytes(ico); int count = BitConverter.ToUInt16(f, 4);
    IntPtr h = BeginUpdateResource(exe, false); if (h == IntPtr.Zero) throw new Exception("cannot open exe, error " + Marshal.GetLastWin32Error());
    // the "group" record lists the sizes; it is the .ico header with each file offset swapped for a resource number
    var grp = new MemoryStream(); grp.Write(f, 0, 6);
    for (int i = 0; i < count; i++) {
      int e = 6 + 16 * i, size = BitConverter.ToInt32(f, e + 8), offset = BitConverter.ToInt32(f, e + 12);
      byte[] img = new byte[size]; Array.Copy(f, offset, img, 0, size);
      if (!UpdateResource(h, (IntPtr)3, (IntPtr)(i + 1), 0, img, size)) throw new Exception("icon image failed, error " + Marshal.GetLastWin32Error());
      grp.Write(f, e, 12); grp.Write(BitConverter.GetBytes((ushort)(i + 1)), 0, 2);
    }
    byte[] g = grp.ToArray();
    if (!UpdateResource(h, (IntPtr)14, (IntPtr)1, 0, g, g.Length)) throw new Exception("icon group failed, error " + Marshal.GetLastWin32Error());
    byte[] ver = Record(version);
    if (!UpdateResource(h, (IntPtr)16, (IntPtr)1, 0x409, ver, ver.Length)) throw new Exception("version failed, error " + Marshal.GetLastWin32Error());
    // Windows' newer way of handing out memory (Windows 10 2004 and later; an older one skips the line): freed memory goes back sooner, 4 to 5 MB less held for nothing
    byte[] man = Encoding.UTF8.GetBytes("<assembly xmlns=\"urn:schemas-microsoft-com:asm.v1\" manifestVersion=\"1.0\"><application xmlns=\"urn:schemas-microsoft-com:asm.v3\"><windowsSettings><heapType xmlns=\"http://schemas.microsoft.com/SMI/2020/WindowsSettings\">SegmentHeap</heapType></windowsSettings></application></assembly>");
    if (!UpdateResource(h, (IntPtr)24, (IntPtr)1, 0x409, man, man.Length)) throw new Exception("manifest failed, error " + Marshal.GetLastWin32Error());
    if (!EndUpdateResource(h, false)) throw new Exception("saving failed, error " + Marshal.GetLastWin32Error());
  }
}
'@
$version = [regex]::Match([IO.File]::ReadAllText("$PSScriptRoot\Cargo.toml"), '(?m)^version = "([\d.]+)"').Groups[1].Value
# (a program just copied is held for a moment by the virus scanner: tried again for about 10 seconds, then it stops with the error)
for ($try = 1; ; $try++) { try { [Stamp]::Run((Resolve-Path $Exe).Path, (Resolve-Path $Ico).Path, $version); break } catch { if ($try -ge 10) { throw }; Start-Sleep 1 } }
"icon and version $version stamped into $Exe"
