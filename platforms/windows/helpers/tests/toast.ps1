# On a real Windows with a desktop: a notification is seen, not seen while a mode is on, still kept in the list, and seen again.
# The notification service must not fall over meanwhile.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$null = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType = WindowsRuntime]
$app = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
cargo test --lib --locked -q -- --ignored wake
Start-Sleep 8
$start = Get-Date
$bad = 0
# True when the light bubble lies over the dark corner of the screen.
function Seen($name) {
  $x = New-Object Windows.Data.Xml.Dom.XmlDocument
  $x.LoadXml("<toast><visual><binding template='ToastGeneric'><text>$name</text></binding></visual></toast>")
  [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($app).Show((New-Object Windows.UI.Notifications.ToastNotification $x))
  Start-Sleep 2
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object System.Drawing.Bitmap 300, 20
  [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Right - 340, $b.Bottom - 95, 0, 0, $i.Size)
  $light = 0
  for ($n = 0; $n -lt 300; $n += 3) { if ($i.GetPixel($n, 16).GetBrightness() -gt .8) { $light++ } }
  Start-Sleep 7
  "$name $light/100, kept $(@([Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory($app)).Count)" | Out-Host
  $light -gt 85
}
function Want($what, $is, $want) { if ($is -ne $want) { "WRONG: $what" | Out-Host; $script:bad++ } }
function Kept { @([Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory($app)).Count }
# A desktop that has just started may still be too slow for the first bubbles.
for ($n = 1; $n -le 4; $n++) { $seen = Seen "first$n"; if ($seen) { break } }
Want 'seen at first' $seen $true
$before = Kept
$p = Start-Process cargo -ArgumentList 'test --lib --locked -q -- --ignored --nocapture hold' -NoNewWindow -PassThru
Start-Sleep 4
Want 'quiet in a mode' (Seen 'quiet') $false
$p.WaitForExit()
Want 'kept in the list' ((Kept) -gt $before) $true
Want 'seen again' (Seen 'again') $true
$crashes = Get-WinEvent -FilterHashtable @{LogName='Application'; Id=1000; ProviderName='Application Error'; StartTime=$start} -ErrorAction SilentlyContinue
$crashes | ForEach-Object { $_.Message.Split("`n")[0] }
Want 'no crash' (@($crashes | Where-Object { $_ }).Count) 0
exit $bad
