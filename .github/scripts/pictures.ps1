Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Input {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string kind, string title);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfo(uint action, uint value, string path, uint flags);
}
"@
$ErrorActionPreference = "Stop"
$null = [Input]::SetProcessDPIAware()
$out = New-Item -ItemType Directory -Force pictures

function Press([byte[]]$keys) {
    foreach ($key in $keys) { [Input]::keybd_event($key, 0, 0, [UIntPtr]::Zero) }
    [array]::Reverse($keys)
    foreach ($key in $keys) { [Input]::keybd_event($key, 0, 2, [UIntPtr]::Zero) }
}

function Picture($name) {
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $area.Width, $area.Height
    [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
    $picture.Save("$out\$name.png")
}

$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$wall = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
$paint = [System.Drawing.Graphics]::FromImage($wall)
$paint.SmoothingMode = "AntiAlias"
$paint.Clear([System.Drawing.ColorTranslator]::FromHtml("#2B2752"))
$dot = New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml("#3B366B"))
$row = 0
for ($y = 27; $y -lt $screen.Height; $y += 60) {
    for ($x = 27 + ($row % 2) * 30; $x -lt $screen.Width; $x += 60) { $paint.FillEllipse($dot, $x, $y, 7, 7) }
    $row++
}
$paint.Dispose()
$wallFile = Join-Path $env:TEMP "window-gravity-wall.bmp"
$wall.Save($wallFile, [System.Drawing.Imaging.ImageFormat]::Bmp)
$null = [Input]::SystemParametersInfo(0x0014, 0, $wallFile, 3)

Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced HideIcons 1
Stop-Process -Name explorer -Force
Start-Sleep 5
foreach ($title in "System Properties", "Performance Options") {
    $null = [Input]::ShowWindow([Input]::FindWindow("#32770", $title), 0)
}
(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep 1
Start-Process target\release\examples\demo-windows.exe
Start-Sleep 2
Start-Process target\release\window-gravity.exe
Start-Sleep 2
Picture "1-before"
function PointAt([int]$x, [int]$y) {
    [Input]::mouse_event(0x8001, [int]($x * 65536 / $screen.Width) + 1, [int]($y * 65536 / $screen.Height) + 1, 0, [UIntPtr]::Zero)
}

function Button([int]$x, [int]$y, [uint32]$flags) {
    PointAt $x $y
    Start-Sleep -Milliseconds 100
    [Input]::mouse_event($flags, 0, 0, 0, [UIntPtr]::Zero)
}

Press 0x5B, 0x10, 0x47
foreach ($frame in 1..6) { Start-Sleep -Milliseconds 150; Picture "2-fall-$frame" }
Start-Sleep -Milliseconds 1200
Picture "3-pile"

Button 900 830 0x0008
Start-Sleep -Milliseconds 120
Picture "4-explosion"
Button 900 830 0x0010
Start-Sleep 3
Button 960 450 0x0020
Start-Sleep -Milliseconds 1200
Picture "5-black-hole"
Button 960 450 0x0040
Start-Sleep 3

Press 0x1B
Start-Sleep 2
Press 0x5B, 0x10, 0x47
Start-Sleep 3
Press 0x25
Start-Sleep 3
Picture "6-tilted"
Press 0x28
Start-Sleep 4
Button 300 950 0x0002
foreach ($step in 1..10) { PointAt (300 + $step * 70) (950 - $step * 55); Start-Sleep -Milliseconds 30 }
[Input]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 200
Picture "7-throw"
Start-Sleep 3
Press 0x1B
Start-Sleep 2
Picture "8-back"
Get-Process demo-windows, window-gravity | Select-Object ProcessName, Responding, CPU, WorkingSet64
