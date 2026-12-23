Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Input {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern IntPtr GetConsoleWindow();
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

Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced HideIcons 1
Stop-Process -Name explorer -Force
Start-Sleep 5
$dialog = New-Object -ComObject WScript.Shell
if ($dialog.AppActivate("System Properties")) { $dialog.SendKeys("{ENTER}") }
(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep 1
Start-Process target\release\examples\demo-windows.exe
Start-Sleep 2
Start-Process target\release\window-gravity.exe
Start-Sleep 2
Picture "1-before"
Press 0x11, 0x12, 0x47
foreach ($frame in 1..6) { Start-Sleep -Milliseconds 150; Picture "2-fall-$frame" }
Start-Sleep 5
Picture "3-pile"
Press 0x1B
Start-Sleep 2
Picture "4-back"
Get-Process demo-windows, window-gravity | Select-Object ProcessName, Responding, CPU, WorkingSet64
