Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; 
public class Q {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct WC { public uint style; public IntPtr proc; public int a, b; public IntPtr inst, icon, cur, br; public string menu, name; }
  [DllImport("kernel32")] static extern void Sleep(uint n);
  struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public P p; public uint q; }
  struct BI { public int size, w, h; public short planes, bits; public int a, b, c, d, e, f; }
  [DllImport("user32")] static extern bool PeekMessageW(out MSG m, IntPtr h, uint a, uint b, uint r);
  [DllImport("user32")] static extern IntPtr DispatchMessageW(ref MSG m);
  [DllImport("user32")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("gdi32")] static extern uint GetPixel(IntPtr d, int x, int y);
  [DllImport("gdi32")] static extern IntPtr CreateDIBSection(IntPtr d, ref BI b, uint u, out IntPtr px, IntPtr s, uint o);
  delegate IntPtr WP(IntPtr h, uint m, IntPtr w, IntPtr l);
  public struct P { public int X, Y; }
  [StructLayout(LayoutKind.Sequential, Pack = 1)] struct BF { public byte op, fl, a, f; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateWindowExW(uint ex, string c, string n, uint s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr z);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32")] static extern IntPtr GetShellWindow();
  [DllImport("user32", SetLastError = true)] static extern IntPtr SetParent(IntPtr h, IntPtr p);
  [DllImport("user32")] static extern int GetWindowLongW(IntPtr h, int i);
  [DllImport("user32")] static extern int SetWindowLongW(IntPtr h, int i, int v);
  [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  [DllImport("user32", SetLastError = true)] static extern bool UpdateLayeredWindow(IntPtr h, IntPtr d, ref P at, ref P size, IntPtr s, ref P src, uint key, ref BF b, uint f);
  [DllImport("user32", SetLastError = true)] static extern bool SetLayeredWindowAttributes(IntPtr h, uint k, byte a, uint f);
  [DllImport("user32")] static extern bool DestroyWindow(IntPtr h);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder b, int n);
  [DllImport("user32")] static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] static extern bool SetProcessDPIAware();
  [DllImport("gdi32")] static extern IntPtr CreateSolidBrush(uint c);
  [DllImport("gdi32")] static extern IntPtr CreateCompatibleDC(IntPtr d);
  [DllImport("gdi32")] static extern IntPtr SelectObject(IntPtr d, IntPtr o);
  static WP keep = (h, m, w, l) => DefWindowProcW(h, m, w, l);
  static string Cls(IntPtr h) { var b = new System.Text.StringBuilder(64); GetClassNameW(h, b, 64); return b.ToString(); }
  static void Tree(IntPtr h, int d) { if (d > 4) return; Console.WriteLine(new string(' ', d * 2) + Cls(h) + " style " + GetWindowLongW(h, -16).ToString("x") + " ex " + GetWindowLongW(h, -20).ToString("x") + " visible " + IsWindowVisible(h)); for (var c = GetWindow(h, 5); c != IntPtr.Zero; c = GetWindow(c, 2)) Tree(c, d + 1); }
  static void Pump(int ms) { int t = Environment.TickCount; while (Environment.TickCount - t < ms) { MSG m; while (PeekMessageW(out m, IntPtr.Zero, 0, 0, 1)) DispatchMessageW(ref m); Sleep(10); } }
  static string Ulw(IntPtr h, int x, int y) {
    var bi = new BI { size = 40, w = 200, h = 100, planes = 1, bits = 32 }; IntPtr px;
    var dc = CreateCompatibleDC(IntPtr.Zero); SelectObject(dc, CreateDIBSection(dc, ref bi, 0, out px, IntPtr.Zero, 0));
    for (int i = 0; i < 20000; i++) Marshal.WriteInt32(px, i * 4, unchecked((int)0xffff00ff));
    P at; at.X = x; at.Y = y; P s; s.X = 200; s.Y = 100; var z = new P(); var f = new BF { a = 255, f = 1 };
    return UpdateLayeredWindow(h, IntPtr.Zero, ref at, ref s, dc, ref z, 0, ref f, 2) ? "ok" : "error " + Marshal.GetLastWin32Error();
  }
  static string Pixel(int x, int y) { return GetPixel(GetDC(IntPtr.Zero), x, y).ToString("x6"); }
  [DllImport("user32")] static extern IntPtr WindowFromPoint(P p);
  public static void Run() {
    SetProcessDPIAware();
    var c = new WC { proc = Marshal.GetFunctionPointerForDelegate(keep), br = CreateSolidBrush(0xff00ff), name = "ProbeW" }; RegisterClassW(ref c);
    var shell = GetShellWindow(); var host = shell; var def = FindWindowExW(shell, IntPtr.Zero, "SHELLDLL_DefView", null);
    if (def == IntPtr.Zero) { host = IntPtr.Zero; while ((host = FindWindowExW(IntPtr.Zero, host, "WorkerW", null)) != IntPtr.Zero && (def = FindWindowExW(host, IntPtr.Zero, "SHELLDLL_DefView", null)) == IntPtr.Zero) {} }
    var list = FindWindowExW(def, IntPtr.Zero, "SysListView32", null);
    Tree(host, 0); P q; q.X = 500; q.Y = 350; Console.WriteLine("there: " + Cls(WindowFromPoint(q)) + " " + Pixel(500, 350));
    const uint L = 0x80000, N = 0x08000080;
    int x = 400, y = 300;
    foreach (var v in new[] { "top", "popup>child", "created child", "toggled layer", "SLWA child", "plain child", "in DefView", "in list", "ULW before", "toggled, SWP frame" }) {
      uint ex = N | (v == "plain child" ? 0 : L); IntPtr par = v == "in DefView" ? def : v == "in list" ? list : host; string r = "-"; IntPtr old = (IntPtr)1;
      IntPtr h;
      if (v == "created child") h = CreateWindowExW(ex, "ProbeW", v, 0x40000000, x, y, 200, 100, par, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
      else h = CreateWindowExW(ex, "ProbeW", v, 0x80000000, x, y, 200, 100, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
      if (v == "ULW before") r = Ulw(h, x, y);
      if (v != "top" && v != "created child") { SetWindowLongW(h, -16, 0x40000000); old = SetParent(h, par); if (old == IntPtr.Zero) r = "parent error " + Marshal.GetLastWin32Error(); }
      if (v.StartsWith("toggled")) { SetWindowLongW(h, -20, (int)N); if (v.EndsWith("frame")) SetWindowPos(h, IntPtr.Zero, 0, 0, 0, 0, 0x33); SetWindowLongW(h, -20, (int)ex); }
      if (v == "SLWA child") r = SetLayeredWindowAttributes(h, 0, 255, 2) ? "ok" : "error"; else if (v != "plain child") r += " " + Ulw(h, x, y);
      SetWindowPos(h, IntPtr.Zero, x, y, 200, 100, 0x50);
      if (v != "SLWA child" && v != "plain child") r += " " + Ulw(h, x, y);
      Pump(700); var one = Pixel(x + 100, y + 50) + " " + Cls(WindowFromPoint(q));
      Console.WriteLine("{0,-20} {1,-16} pixel {2} ex {3:x} style {4:x} visible {5}", v, r, one, GetWindowLongW(h, -20), GetWindowLongW(h, -16), IsWindowVisible(h));
      DestroyWindow(h); Pump(400);
    }
  }
}
"@
Stop-Process -Name SystemPropertiesPerformance -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 3
[Environment]::OSVersion.Version.ToString()
[Q]::Run()
