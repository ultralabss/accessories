# Records the real screen and looks into the files: record.ps1 <exe> <folder> [first arguments of the exe, such as --shot]
param([string]$exe, [string]$out, [string[]]$first = @())
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force $out | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class W {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern uint RegisterWindowMessageW(string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
}
"@
[W]::SetProcessDPIAware() | Out-Null
$log = "$env:APPDATA/Ultra Accessories/shots.log"
$order = [W]::RegisterWindowMessageW("UltraAccessories.Record")
$screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
$ff = python -c "import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())"
function Say($n) { [W]::PostMessageW([W]::FindWindowW("UltraRecord", [NullString]::Value), $order, [IntPtr]$n, [IntPtr]0) | Out-Null }
function Until($what, $seconds, $test) {
  $t = Get-Date
  while (!(& $test)) {
    if (((Get-Date) - $t).TotalSeconds -gt $seconds) { Get-Content $log -ErrorAction SilentlyContinue; throw "waited for $what" }
    Start-Sleep -Milliseconds 50
  }
}
function Map($path) {
  $i = [System.Drawing.Bitmap]::FromFile($path)
  for ($y = 0; $y -lt 20; $y++) {
    $row = ""
    for ($x = 0; $x -lt 80; $x++) {
      $p = $i.GetPixel([int](($x + 0.5) * $i.Width / 80), [int](($y + 0.5) * $i.Height / 20))
      $v = $p.GetBrightness()
      $row += if ($p.R - [Math]::Max($p.G, $p.B) -gt 80) { "R" } elseif ($p.B - [Math]::Max($p.R, $p.G) -gt 80) { "B" } elseif ($v -gt 0.8) { "#" } elseif ($v -gt 0.4) { "+" } elseif ($v -gt 0.1) { ":" } else { "." }
    }
    Write-Host $row
  }
  $i.Dispose()
}
function Shot($name) {
  $i = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
  [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
  $i.Save("$out/$name.png"); $i.Dispose()
  Write-Host "-- $name"; Map "$out/$name.png"
}
function Drag($a, $b, $c, $d) {
  [W]::SetCursorPos($a, $b) | Out-Null; Start-Sleep -Milliseconds 300
  [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
  foreach ($k in 1..10) { [W]::SetCursorPos($a + ($c - $a) * $k / 10, $b + ($d - $b) * $k / 10) | Out-Null; Start-Sleep -Milliseconds 30 }
  [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}
# Records for $seconds after `$choose`, with a pause of 2 s in the middle, and checks the file.
function Record($name, $words, $choose, $w, $h, $seconds, $stop) {
  Write-Host "==== $name"
  $before = (Get-Date)
  $p = Start-Process $exe -ArgumentList ($first + $words) -PassThru
  & $choose
  Until "the recording" 20 { [W]::FindWindowW("UltraRecord", [NullString]::Value) -ne [IntPtr]::Zero }
  Until "its start" 20 { (Get-Content $log -Raw -ErrorAction SilentlyContinue) -match "video \d+x\d+" }
  Start-Sleep -Milliseconds ($seconds * 500)
  Shot "$name-screen"
  Say 1; Start-Sleep 2; Shot "$name-paused"; Say 1
  Start-Sleep -Milliseconds ($seconds * 500)
  & $stop
  if (!$p.WaitForExit(20000)) { Get-Content $log; throw "it did not end" }
  Get-Content $log; Remove-Item $log
  $f = Get-ChildItem ([Environment]::GetFolderPath("MyVideos")) -Recurse -Filter *.mp4 | Where-Object LastWriteTime -gt $before | Select-Object -First 1
  if (!$f) { throw "no file" }
  Copy-Item $f.FullName "$out/$name.mp4"
  $clip = [System.Windows.Forms.Clipboard]::GetFileDropList()
  Write-Host "$($f.FullName) $($f.Length) bytes, on the clipboard: $clip"
  $info = (& $ff -hide_banner -i "$out/$name.mp4" -map 0:v -f null - 2>&1 | Out-String)
  $info -split "`n" | Where-Object { $_ -match "Duration|Stream|frame=" } | Select-Object -Last 5 | Write-Host
  & $ff -hide_banner -loglevel error -y -ss 1 -i "$out/$name.mp4" -frames:v 1 "$out/$name-video.png"
  Write-Host "-- in the video"; Map "$out/$name-video.png"
  if ($w -and $info -notmatch "${w}x${h}") { throw "not ${w}x${h}" }
  $null = $info -match "Duration: 00:00:(\d+\.\d+)"
  $long = [double]$Matches[1]
  if ([Math]::Abs($long - $seconds) -gt 1.5) { throw "$long s instead of about $seconds" }
  if ("$clip" -ne $f.FullName) { throw "not on the clipboard" }
}
$keys = { param($k) [System.Windows.Forms.SendKeys]::SendWait($k) }
# Something to see: half red, half blue, with a moving line.
$see = Start-Process pwsh -PassThru -ArgumentList "-NoProfile", "-Command", @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object System.Windows.Forms.Form; $f.Text = 'Seen'; $f.StartPosition = 'Manual'; $f.SetBounds(200, 200, 600, 400)
$a = New-Object System.Windows.Forms.Panel; $a.BackColor = 'Red'; $a.SetBounds(0, 0, 300, 400); $f.Controls.Add($a)
$b = New-Object System.Windows.Forms.Panel; $b.BackColor = 'Blue'; $b.SetBounds(300, 0, 300, 400); $f.Controls.Add($b)
$l = New-Object System.Windows.Forms.Panel; $l.BackColor = 'White'; $l.SetBounds(0, 0, 20, 30); $a.Controls.Add($l)
$t = New-Object System.Windows.Forms.Timer; $t.Interval = 16; $t.Add_Tick({ $l.Top = ($l.Top + 4) % 360 }); $t.Start()
$f.TopMost = $true; [void]$f.ShowDialog()
'@
try {
  Start-Sleep 5
  Remove-Item $log -ErrorAction SilentlyContinue
  Record "screen" @("screen", "--video", "--now") {} ($screen.Width -band -2) ($screen.Height -band -2) 4 { Say 2 }
  Record "area" @("area") {
    Until "the choosing" 20 { [W]::FindWindowW("UltraShot", [NullString]::Value) -ne [IntPtr]::Zero }
    Start-Sleep 1; Shot "choose-photo"
    & $keys "v"; Start-Sleep 1; Shot "choose-video"
    Drag 250 260 650 560
  } 400 300 4 { Start-Process $exe -ArgumentList ($first + "area") }
  Record "window" @("window", "--video") {
    Until "the choosing" 20 { [W]::FindWindowW("UltraShot", [NullString]::Value) -ne [IntPtr]::Zero }
    Start-Sleep 1; Drag 400 400 401 401
  } 0 0 4 { Stop-Process $see }
} finally { Stop-Process $see -ErrorAction SilentlyContinue }
