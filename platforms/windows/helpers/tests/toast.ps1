# Shows notifications with and without the switches the modes use, and prints what the corner of the screen looked like.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$null = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType = WindowsRuntime]
$app = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\$app"
$out = "$env:TEMP\toast"; $null = mkdir $out -Force
function Bell($t) { cmd /c "cargo test --lib --locked -q -- --ignored --nocapture $t 2>&1" | Select-String PUT | ForEach-Object { "$_" } }
function Toast($name) {
  $x = New-Object Windows.Data.Xml.Dom.XmlDocument
  $x.LoadXml("<toast><visual><binding template='ToastGeneric'><text>$name</text></binding></visual></toast>")
  $n = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($app)
  $n.Show((New-Object Windows.UI.Notifications.ToastNotification $x))
  Start-Sleep 2
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object System.Drawing.Bitmap 420, 260
  [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Right - 420, $b.Bottom - 260, 0, 0, $i.Size)
  $i.Save("$out\$name.jpg", [System.Drawing.Imaging.ImageFormat]::Jpeg)
  "PIC $name " + [Convert]::ToBase64String([IO.File]::ReadAllBytes("$out\$name.jpg"))
  Start-Sleep 7
  $h = [Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory($app)
  "KEPT $name $($h.Count) setting $($n.Setting)"
}
Bell put_off
Toast first
"KEY " + (Get-ItemProperty $key -ErrorAction SilentlyContinue | Out-String)
if (!(Test-Path -LiteralPath $key)) { $null = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey("Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\$app") }
$k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey("Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\$app", $true)
$k.SetValue("ShowBanner", 0, "DWord")
Toast nobanner
$k.DeleteValue("ShowBanner")
Toast again
Bell put_on
Toast quiet
Bell put_off
Toast after
Get-WinEvent -FilterHashtable @{LogName='Application'; Id=1000} -MaxEvents 6 -ErrorAction SilentlyContinue | ForEach-Object { "CRASH $($_.TimeCreated) " + $_.Message.Split("`n")[0] }
Get-Process explorer, ShellExperienceHost -ErrorAction SilentlyContinue | ForEach-Object { "PROC $($_.Name) $($_.SessionId)" }
exit 0
