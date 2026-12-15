# Brings the Windows taskbar back by hand.
#
# Glint does this itself when it quits, when it crashes, and on Ctrl+Alt+Shift+T.
# This script is the last resort for when none of that is around any more, for
# example after deleting the program while it was still running.
#
#   powershell -ExecutionPolicy Bypass -File restore-taskbar.ps1

$ErrorActionPreference = 'Stop'

Add-Type -Namespace Glint -Name Shell -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)]
public struct RECT { public int left, top, right, bottom; }

[StructLayout(LayoutKind.Sequential)]
public struct APPBARDATA {
    public int cbSize;
    public IntPtr hWnd;
    public uint uCallbackMessage;
    public uint uEdge;
    public RECT rc;
    public IntPtr lParam;
}

[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern IntPtr FindWindowW(string className, string title);

[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string className, string title);

[DllImport("user32.dll")]
public static extern bool ShowWindow(IntPtr window, int command);

[DllImport("shell32.dll")]
public static extern UIntPtr SHAppBarMessage(uint message, ref APPBARDATA data);
'@

$SW_SHOWNA = 8
$ABM_GETSTATE = 4
$ABM_SETSTATE = 10
$ABS_AUTOHIDE = 1
$ABS_ALWAYSONTOP = 2

# Stop a running copy first, otherwise it hides the taskbar again half a second later.
Get-Process -Name glint -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300

# a plain $null would be passed on as an empty string, which is a different question
$anyTitle = [NullString]::Value

$main = [Glint.Shell]::FindWindowW('Shell_TrayWnd', $anyTitle)
if ($main -eq [IntPtr]::Zero) {
    Write-Host 'No taskbar found. Is Explorer running? Start it from Task Manager (File > Run new task > explorer) and run this again.'
    exit 1
}

$bars = @($main)
$after = [IntPtr]::Zero
for ($i = 0; $i -lt 32; $i++) {
    $after = [Glint.Shell]::FindWindowExW([IntPtr]::Zero, $after, 'Shell_SecondaryTrayWnd', $anyTitle)
    if ($after -eq [IntPtr]::Zero) { break }
    $bars += $after
}
foreach ($bar in $bars) {
    [void][Glint.Shell]::ShowWindow($bar, $SW_SHOWNA)
}

# What the taskbar was set to before Glint touched it. No file means Glint already
# put it back, and the only thing left to do was to show the windows.
$stateFile = Join-Path $env:APPDATA 'glint\taskbar.json'
if (Test-Path $stateFile) {
    $autohide = $false
    try { $autohide = [bool](Get-Content $stateFile -Raw | ConvertFrom-Json).autohide } catch {}

    $data = New-Object Glint.Shell+APPBARDATA
    $data.cbSize = [Runtime.InteropServices.Marshal]::SizeOf($data)
    $data.hWnd = $main
    $current = [Glint.Shell]::SHAppBarMessage($ABM_GETSTATE, [ref]$data).ToUInt32()

    $wanted = $current -band $ABS_ALWAYSONTOP
    if ($autohide) { $wanted = $wanted -bor $ABS_AUTOHIDE }
    $data.lParam = [IntPtr]$wanted
    [void][Glint.Shell]::SHAppBarMessage($ABM_SETSTATE, [ref]$data)

    Remove-Item $stateFile -Force
}

Remove-Item (Join-Path $env:APPDATA 'glint\band.json') -Force -ErrorAction SilentlyContinue

Write-Host "Taskbar restored ($($bars.Count) found)."
