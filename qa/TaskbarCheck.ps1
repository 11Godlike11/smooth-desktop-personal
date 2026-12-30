# Run in the desktop session as an ordinary user. No clicks, input injection, shell changes or file output.
# .\TaskbarCheck.ps1 -Seconds 30
# After exiting the personal edition: .\TaskbarCheck.ps1 -Mode Restored
[CmdletBinding()]
param(
    [ValidateSet('Active','Restored')][string]$Mode = 'Active',
    [ValidateRange(1,120)][int]$Seconds = 15
)
$ErrorActionPreference = 'Stop'
if (-not ('PersonalBarProbe' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Collections.Generic;
public static class PersonalBarProbe {
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int L,T,R,B; }
    [StructLayout(LayoutKind.Sequential)] struct Point { public int X,Y; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string name, string title);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr GetProp(IntPtr hwnd, string key);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")] static extern bool GetLayeredWindowAttributes(IntPtr hwnd, out uint key, out byte alpha, out uint flags);
    [DllImport("user32.dll")] static extern bool GetCursorPos(out Point pt);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point pt);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flag);
    public sealed class Bar {
        public string Name;
        public uint ExplorerPID;
        public bool Visible, EmptyRegion, AlphaZero, OwnClip, OwnLayer, Hit;
    }
    public static List<Bar> Read() {
        var bars = new List<Bar>();
        Point pt;
        var hit = GetCursorPos(out pt) ? GetAncestor(WindowFromPoint(pt), 2) : IntPtr.Zero;
        foreach (var cls in new[] { "Shell_TrayWnd", "Shell_SecondaryTrayWnd" }) {
            var hwnd = IntPtr.Zero;
            while ((hwnd = FindWindowEx(IntPtr.Zero, hwnd, cls, null)) != IntPtr.Zero) {
                uint pid, key, flags;
                byte alpha;
                Rect bounds;
                GetWindowThreadProcessId(hwnd, out pid);
                try {
                    using (var proc = Process.GetProcessById((int)pid)) {
                        if (!String.Equals(proc.ProcessName,"explorer",StringComparison.OrdinalIgnoreCase)) continue;
                    }
                } catch (ArgumentException) { continue; }
                bars.Add(new Bar {
                    Name = cls, ExplorerPID = pid, Visible = IsWindowVisible(hwnd),
                    EmptyRegion = GetWindowRgnBox(hwnd, out bounds) == 1,
                    AlphaZero = GetLayeredWindowAttributes(hwnd, out key, out alpha, out flags) && (flags & 2) != 0 && alpha == 0,
                    OwnClip = GetProp(hwnd,"SmoothDesktop.Personal.Clip") != IntPtr.Zero,
                    OwnLayer = GetProp(hwnd,"SmoothDesktop.Personal.Clear") != IntPtr.Zero,
                    Hit = hit == hwnd
                });
            }
        }
        return bars;
    }
}
'@
}
if ($Mode -eq 'Active') {
    Write-Host "Move the pointer to the bottom edge of each screen. Try Win+Tab, Ctrl+Win+D and Ctrl+Win+Left/Right."
    Write-Host "If you created a test desktop, close only that desktop in Task View."
    Write-Host "Verify Task View visually. This diagnostic samples Explorer's taskbar windows, pointer hits and virtual desktop changes."
} else {
    Write-Host 'After quitting, check that the Windows taskbar works as before.'
}
$bad = $missing = $samples = $weaker = 0
$desks = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops'
$last = $null
$maxCount = $changes = 0
$minCount = [int]::MaxValue
$clock = [Diagnostics.Stopwatch]::StartNew()
do {
    $bars = [PersonalBarProbe]::Read()
    if (-not ($bars | Where-Object Name -eq 'Shell_TrayWnd')) { $missing++ }
    foreach ($b in $bars) {
        if ($Mode -eq 'Active') {
            if ($b.Hit -or ($b.Visible -and -not $b.EmptyRegion -and -not $b.AlphaZero)) { $bad++ }
            if (-not ($b.EmptyRegion -and $b.OwnClip)) { $weaker++ }
        } elseif ($b.OwnClip -or $b.OwnLayer) { $bad++ }
    }
    if ($Mode -eq 'Active') {
        # This registry snapshot is optional on builds that expose it. No desktop names or IDs leave the script.
        $view = Get-ItemProperty -LiteralPath $desks -ErrorAction SilentlyContinue
        if ($view.VirtualDesktopIDs -and $view.CurrentVirtualDesktop.Length -eq 16) {
            $count = [int]($view.VirtualDesktopIDs.Length / 16)
            $minCount = [Math]::Min($minCount, $count)
            $maxCount = [Math]::Max($maxCount, $count)
            $now = [Convert]::ToBase64String($view.CurrentVirtualDesktop)
            if ($last -and $now -ne $last) { $changes++ }
            $last = $now
        }
    }
    $samples++
    Start-Sleep -Milliseconds 100
} while ($clock.Elapsed.TotalSeconds -lt $Seconds)
$bars | Format-Table Name,ExplorerPID,Visible,EmptyRegion,AlphaZero,OwnClip,OwnLayer,Hit -AutoSize
Write-Host "Samples: $samples. Missing primary bar: $missing. Unexpected states: $bad."
if ($maxCount) { Write-Host "Virtual desktop count ranged from $minCount to $maxCount. Current desktop changes observed: $changes." }
if ($weaker) { Write-Warning "No personal region guard in $weaker bar observations. Inspect the monitor visually, especially on pointer contact." }
if ($missing -or $bad) { throw 'Check the above rows and retry after the desktop has settled.' }
