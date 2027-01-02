# Runs bar, island and widgets on a real desktop, opens the gallery out of the dock and closes it again.
# usage: desktop.ps1 <UltraAccessories.exe> <folder for pictures>
param($Exe, $Out)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class U {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern uint RegisterWindowMessage(string s);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, IntPtr c, uint f);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr p, IntPtr after, string c, string t);
  // How many windows of the bar have a size; that of the dock for the mouse has none while it is lent.
  public static int Sized() { int n = 0; R r; for (IntPtr h = IntPtr.Zero; (h = FindWindowEx(IntPtr.Zero, h, "UltraBar", null)) != IntPtr.Zero;) { GetWindowRect(h, out r); if (r.Ri - r.L > 100) n++; } return n; }
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  public struct P { public int X, Y; }
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  public static IntPtr At(int x, int y) { P p; p.X = x; p.Y = y; return GetAncestor(WindowFromPoint(p), 2); }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, System.Text.StringBuilder b, int n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  static string Name(IntPtr h) { var b = new System.Text.StringBuilder(64); GetClassName(h, b, 64); return b.ToString(); }
  public static string ClassAt(int x, int y) { P p; p.X = x; p.Y = y; return Name(WindowFromPoint(p)); }
  static int Count(IntPtr p, bool all) { int n = 0; IntPtr c = IntPtr.Zero; while ((c = FindWindowEx(p, c, "UltraWidget", null)) != IntPtr.Zero) if (all || IsWindowVisible(c)) n++; return n; }
  // Widgets in the window that holds the icons, and those that are windows of their own.
  public static int Inside() {
    IntPtr h = FindWindow("Progman", null);
    if (FindWindowEx(h, IntPtr.Zero, "SHELLDLL_DefView", null) == IntPtr.Zero) { h = IntPtr.Zero; while ((h = FindWindowEx(IntPtr.Zero, h, "WorkerW", null)) != IntPtr.Zero && FindWindowEx(h, IntPtr.Zero, "SHELLDLL_DefView", null) == IntPtr.Zero) {} }
    h = h == IntPtr.Zero ? h : FindWindowEx(h, IntPtr.Zero, "SHELLDLL_DefView", null); return h == IntPtr.Zero ? 0 : Count(h, false);
  }
  public static int Loose() { return Count(IntPtr.Zero, true); }
  public struct R { public int L, T, Ri, B; }
}
"@
[U]::SetProcessDPIAware() | Out-Null
New-Item -ItemType Directory -Force $Out | Out-Null
# Servers do without animations.
[U]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 0) | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { "resolution: $_" }
$b = [System.Windows.Forms.SystemInformation]::VirtualScreen
"screen $($b.Width) x $($b.Height)"
function Grab($name) {
  $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($i)
  $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $i.Save("$Out/$name.png"); $g.Dispose(); $i.Dispose()
}
function Film($name, $n) {
  # Small pieces are taken faster.
  $q = New-Object System.Drawing.Rectangle 460, 500, 1000, 580
  $all = @(); $t = [Diagnostics.Stopwatch]::StartNew()
  for ($k = 0; $k -lt $n; $k++) {
    $i = New-Object System.Drawing.Bitmap $q.Width, $q.Height
    $g = [System.Drawing.Graphics]::FromImage($i)
    $g.CopyFromScreen($q.Location, [System.Drawing.Point]::Empty, $q.Size); $g.Dispose()
    $all += , @($i, $t.ElapsedMilliseconds)
    Start-Sleep -Milliseconds 15
  }
  foreach ($a in $all) { $a[0].Save(("{0}/{1}-{2:d4}.jpg" -f $Out, $name, $a[1]), [System.Drawing.Imaging.ImageFormat]::Jpeg); $a[0].Dispose() }
}
function Wait-For($what, $test, $secs = 25) {
  for ($k = 0; $k -lt $secs * 5; $k++) { if (& $test) { return }; Start-Sleep -Milliseconds 200 }
  Grab "failed"; throw "waited in vain for: $what"
}
$dir = "$env:APPDATA\Ultra Accessories"
New-Item -ItemType Directory -Force $dir | Out-Null
"lang=sk`nisland=1`nbar=1`ndock=1`nwidgets=1`nweather=0" | Set-Content -Encoding ascii "$dir\island.cfg"
$w = @(); $id = 1
foreach ($k in "discord", "valorant", "steam", "music", "unread") {
  $w += @{ id = $id; widget = $k; size = "medium"; monitor = "\\.\DISPLAY1"; from = "left"; x = 10 + 352 * (($id - 1) % 3); y = 60 + 176 * [math]::Floor(($id - 1) / 3); options = @{} }; $id++
}
@{ version = 1; widgets = $w } | ConvertTo-Json -Depth 5 | Set-Content -Encoding ascii "$dir\widgets.json"
# A notice of the runner itself.
if ($env:CI) { Stop-Process -Name SystemPropertiesPerformance -ErrorAction SilentlyContinue }
(New-Object -ComObject Shell.Application).MinimizeAll()
# Attached is not yet seen: the place of a widget must look different from the bare desktop.
function Look($x, $y) {
  $i = New-Object System.Drawing.Bitmap 40, 40; $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($x, $y, 0, 0, $i.Size); $g.Dispose()
  $s = 0; for ($k = 0; $k -lt 1600; $k += 7) { $c = $i.GetPixel($k % 40, [math]::Floor($k / 40)); $s += $c.R + $c.G + $c.B }; $i.Dispose(); $s / 229 / 3
}
$spots = @(@(230, 150), @(560, 150), @(920, 150), @(230, 320), @(560, 320)); Start-Sleep 2
$bare = $spots | ForEach-Object { Look $_[0] $_[1] }
function Seen($when) {
  $now = $spots | ForEach-Object { Look $_[0] $_[1] }
  "$when, brightness: $(($now | ForEach-Object { [int]$_ }) -join ' '), bare: $(($bare | ForEach-Object { [int]$_ }) -join ' ')"
  for ($k = 0; $k -lt 5; $k++) { if ([math]::Abs($now[$k] - $bare[$k]) -lt 8) { Grab "failed"; throw "$when widget $($k + 1) cannot be seen" } }
}
$run = @()
try {
  $run += Start-Process $Exe "--island" -PassThru
  $run += Start-Process $Exe "--bar" -PassThru
  Wait-For "bar" { [U]::FindWindow("UltraBarInput", [NullString]::Value) -ne [IntPtr]::Zero }
  Start-Sleep 6
  $run += Start-Process $Exe "--widgets" -PassThru
  Wait-For "widgets" { [U]::FindWindow("UltraWidgets", [NullString]::Value) -ne [IntPtr]::Zero }
  Start-Sleep 8
  $ask = [U]::RegisterWindowMessage("UltraAccessories.DockGallery")
  $bar = [U]::FindWindow("UltraBarInput", [NullString]::Value)
  $r = [U]::SendMessage($bar, $ask, [IntPtr]0, [IntPtr]0).ToInt64()
  "dock: {0} {1} {2} {3}" -f ($r -band 0xffff), (($r -shr 16) -band 0xffff), (($r -shr 32) -band 0xffff), (($r -shr 48) -band 0xffff)
  Grab "1-desktop"
  "on the desktop: $([U]::Inside()), loose: $([U]::Loose())"
  if ([U]::Inside() -ne 5 -or [U]::Loose()) { throw "the widgets are not a part of the desktop" }
  Seen "at the start"
  Start-Process $Exe "--widgets --gallery"
  Film "2-open" 60
  Start-Sleep 1; Grab "3-gallery"
  if ([U]::FindWindow("UltraWidgetPanel", [NullString]::Value) -eq [IntPtr]::Zero) { throw "no gallery" }
  # One widget is pulled to the desktop; the gallery goes and comes again.
  $q = New-Object U+R; [U]::GetWindowRect([U]::FindWindow("UltraWidgetPanel", [NullString]::Value), [ref]$q) | Out-Null
  "gallery: $($q.L) $($q.T) $($q.Ri) $($q.B)"
  $x = $q.L + 330; $y = $q.T + 170
  [U]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300; [U]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 100
  for ($k = 1; $k -le 20; $k++) { [U]::SetCursorPos($x + 30 * $k, $y - 15 * $k) | Out-Null; Start-Sleep -Milliseconds 20 }
  Start-Sleep 1; Grab "4-in-hand"; [U]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
  Start-Sleep 2; Grab "5-back"
  [U]::keybd_event(27, 0, 0, [UIntPtr]::Zero); [U]::keybd_event(27, 0, 2, [UIntPtr]::Zero)
  Film "6-close" 30
  Wait-For "the gallery to go" { [U]::FindWindow("UltraWidgetPanel", [NullString]::Value) -eq [IntPtr]::Zero } 10
  Start-Sleep 1; Grab "7-closed"
  if ((Get-Content "$dir\widgets.json" -Raw | ConvertFrom-Json).widgets.Count -ne 6) { throw "the widget was not put on the desktop" }
  # It belongs to the desktop: whoever goes back to a program does not see it any more.
  function Panel { [U]::FindWindow("UltraWidgetPanel", [NullString]::Value) -ne [IntPtr]::Zero }
  function Click($x, $y) { [U]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 200; [U]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [U]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
  $note = Start-Process charmap -PassThru; $run += $note; Start-Sleep 4
  # It lies where the widgets are.
  $n = [U]::FindWindow([NullString]::Value, "Character Map"); [U]::SetWindowPos($n, [IntPtr]::Zero, 20, 80, 0, 0, 0x15) | Out-Null
  (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 2
  Start-Process $Exe "--widgets --gallery"; Start-Sleep 3
  if (!(Panel)) { throw "no gallery beside a program" }
  Click 1600 250; Start-Sleep 1
  if (!(Panel)) { throw "a click on the desktop closed the gallery" }
  Grab "8-desktop"
  $note.Refresh(); $n = $note.MainWindowHandle; if ($n -eq [IntPtr]::Zero) { $n = [U]::FindWindow([NullString]::Value, "Character Map") }
  [U]::ShowWindow($n, 9) | Out-Null
  Wait-For "the gallery to go with the desktop" { !(Panel) } 5
  Start-Sleep 1; Grab "9-program"
  # The same by clicks alone: the first one on the desktop sends the program away, the next one
  # brings it back.
  for ($k = 0; $k -lt 3 -and ![U]::IsIconic($n); $k++) { Click 1600 250; Start-Sleep 3 }
  Grab "91-sent"
  if (![U]::IsIconic($n)) { throw "the click did not clear the desktop" }
  Start-Process $Exe "--widgets --gallery"; Start-Sleep 3
  if (!(Panel)) { throw "no gallery on the cleared desktop" }
  # First the gallery turns into the dock, then the windows fly.
  Click 1600 250
  $t = [Diagnostics.Stopwatch]::StartNew(); $dock = 0; $gone = 0; $fly = 0; $there = 0; $sized = [U]::Sized()
  while ($t.ElapsedMilliseconds -lt 5000 -and !($gone -and $there)) {
    if (!$dock -and [U]::Sized() -gt $sized) { $dock = $t.ElapsedMilliseconds }
    if (!$gone -and !(Panel)) { $gone = $t.ElapsedMilliseconds }
    if (!$fly -and [U]::IsWindowVisible([U]::FindWindow("UltraBarThumb", [NullString]::Value))) { $fly = $t.ElapsedMilliseconds }
    if (!$there -and ![U]::IsIconic($n)) { $there = $t.ElapsedMilliseconds }
    Start-Sleep -Milliseconds 5
  }
  "after the click: dock takes its place $dock ms, gallery gone $gone ms, windows fly $fly ms, program back $there ms"
  if (!$gone) { Grab "failed"; throw "the gallery did not go after a click" }
  if (!$dock -or !$there -or $there -lt $dock) { throw "the program was back before the dock" }
  Start-Sleep 1; Grab "92-back"
  if ([U]::IsIconic($n)) { throw "the click did not bring the program back" }
  # And the widgets are behind it again.
  $q = New-Object U+R; [U]::GetWindowRect($n, [ref]$q) | Out-Null
  if ([U]::At(($q.L + 100), ($q.T + 60)) -ne $n) { throw "something lies over the program" }
  if ([U]::GetForegroundWindow() -ne $n) { throw "the program came back but is not the active one" }
  if ([U]::Inside() -ne 6 -or [U]::Loose()) { throw "not all widgets are a part of the desktop: $([U]::Inside()), loose $([U]::Loose())" }
  # A click on a widget is none on the empty desktop.
  $x = 392; $y = 376
  [U]::SetWindowPos($n, [IntPtr]::Zero, 20, 420, 0, 0, 0x15) | Out-Null; Start-Sleep 1
  "under the click: $([U]::ClassAt($x, $y))"
  if ([U]::ClassAt($x, $y) -ne "UltraWidget") { throw "a widget cannot be clicked" }
  Click $x $y; Start-Sleep 2
  if ([U]::IsIconic($n)) { throw "a click on a widget sent the program away" }
  [U]::SetWindowPos($n, [IntPtr]::Zero, 20, 80, 0, 0, 0x15) | Out-Null
  # Back without becoming the active window, as some programs do.
  [U]::ShowWindow($n, 6) | Out-Null; Start-Sleep 1; [U]::ShowWindow($n, 4) | Out-Null; Start-Sleep 2
  if ([U]::At(120, 140) -ne $n) { throw "something lies over the program that came back quietly" }
  # Windows' own "show desktop" keeps them in sight.
  foreach ($f in 0, 2) { foreach ($k in 0x5B, 0x44) { [U]::keybd_event($k, 0, $f, [UIntPtr]::Zero) } }
  Start-Sleep 3; Grab "93-win-d"
  if ([U]::ClassAt(120, 140) -ne "UltraWidget") { throw "no widget after Win+D but $([U]::ClassAt(120, 140))" }
  Seen "after Win+D"
  # Explorer ends and comes again.
  if ($env:CI) {
    Stop-Process -Name explorer -Force; Start-Sleep 5
    if (!(Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer }
    Wait-For "the widgets after Explorer's restart" { [U]::Inside() -eq 6 -and ![U]::Loose() } 40
    Start-Sleep 3; Grab "94-explorer"; Seen "after Explorer's restart"
  }
  foreach ($p in $run) { if ($p.HasExited) { throw "a part has ended: $($p.ExitCode)" } }
  # Nothing stays on the desktop, even when the program is ended by force.
  $run | Where-Object { !$_.HasExited } | ForEach-Object { $_.Kill() }
  Wait-For "the desktop to be empty" { ![U]::Inside() -and ![U]::Loose() } 5
  Start-Sleep 1; Grab "95-ended"
  if (!(Get-Process explorer -ErrorAction SilentlyContinue)) { throw "Explorer has ended" }
} finally {
  foreach ($p in $run) { if (!$p.HasExited) { $p.Kill() } }
  Copy-Item "$dir\*.log", "$dir\*.txt", "$dir\widgets.json" $Out -ErrorAction SilentlyContinue
  # Small copies go into the log, where they can be seen without the artifact.
  function Show($files, $wide, $high, $across, $name, $part = @(0, 0, $b.Width, $b.Height)) {
    if (!$files) { return }
    $rows = [math]::Ceiling($files.Count / $across)
    $i = New-Object System.Drawing.Bitmap ($wide * $across), ($high * $rows); $g = [System.Drawing.Graphics]::FromImage($i); $g.InterpolationMode = "HighQualityBicubic"
    for ($k = 0; $k -lt $files.Count; $k++) { $f = [System.Drawing.Image]::FromFile($files[$k].FullName); $g.DrawImage($f, (New-Object System.Drawing.Rectangle (($k % $across) * $wide), ([int][math]::Floor($k / $across) * $high), $wide, $high), (New-Object System.Drawing.Rectangle $part), [System.Drawing.GraphicsUnit]::Pixel); $f.Dispose() }
    $m = New-Object System.IO.MemoryStream; $i.Save($m, [System.Drawing.Imaging.ImageFormat]::Jpeg)
    "PICTURE $name"; [Convert]::ToBase64String($m.ToArray()) -split "(.{4000})" | Where-Object { $_ }; "END"
  }
  Show @(Get-ChildItem "$Out\*.png" | Sort-Object Name) 960 540 2 "still"
  Show @(Get-ChildItem "$Out\2-open*.jpg" | Sort-Object Name | Select-Object -Skip 16 -First 44) 320 180 6 "open" @(0, 0, 1000, 562)
  Show @(Get-ChildItem "$Out\6-close*.jpg" | Sort-Object Name | Select-Object -First 30) 320 180 6 "close" @(0, 0, 1000, 562)
  Get-ChildItem "$Out\*.jpg" | ForEach-Object Name | Join-String -Separator " "
  Get-ChildItem "$dir\*.log" | ForEach-Object { "--- $($_.Name)"; Get-Content $_ -Tail 40 }
}
