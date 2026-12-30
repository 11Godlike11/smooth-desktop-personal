# Run in the desktop session as an ordinary user. No clicks, input injection, shell changes or file output.
# .\TaskbarCheck.ps1 -Seconds 30
# After exiting the personal edition: .\TaskbarCheck.ps1 -Mode Restored
[CmdletBinding()]
param(
    [ValidateSet('Active','Restored')][string]$Mode = 'Active',
    [ValidateRange(1,120)][int]$Seconds = 15,
    [switch]$CheckOnly
)
$ErrorActionPreference = 'Stop'
if (-not ('PersonalBarProbeV2' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Collections.Generic;
public static class PersonalBarProbeV2 {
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
    delegate bool Visit(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr hwnd, Visit visit, IntPtr data);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, System.Text.StringBuilder name, int count);
    [DllImport("user32.dll")] static extern IntPtr GetParent(IntPtr hwnd);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr hwnd, uint cmd);
    [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr hwnd, int index);
    public sealed class Bar {
        public string Name, Kind;
        public uint ExplorerPID;
        public bool Visible, StyleVisible, EmptyRegion, AlphaZero, OwnClip, OwnLayer, HiddenPart, Hit, Exposed;
    }
    static bool Transparent(IntPtr h) {
        uint key, flags;
        byte alpha;
        return GetLayeredWindowAttributes(h, out key, out alpha, out flags) && (flags & 2) != 0 && alpha == 0;
    }
    static Bar Inspect(IntPtr h, string cls, string kind, uint pid, bool hit, bool covered) {
        Rect bounds;
        var row = new Bar {
            Name = cls, Kind = kind, ExplorerPID = pid, Visible = IsWindowVisible(h),
            StyleVisible = (GetWindowLongW(h, -16) & 0x10000000) != 0,
            EmptyRegion = GetWindowRgnBox(h, out bounds) == 1, AlphaZero = Transparent(h),
            OwnClip = GetProp(h,"SmoothDesktop.Personal.Clip") != IntPtr.Zero,
            OwnLayer = GetProp(h,"SmoothDesktop.Personal.Clear") != IntPtr.Zero,
            HiddenPart = GetProp(h,"SmoothDesktop.Personal.HiddenPart") != IntPtr.Zero,
            Hit = hit
        };
        row.Exposed = hit || (!covered && row.Visible && !row.EmptyRegion && !row.AlphaZero);
        return row;
    }
    static void Parts(List<Bar> rows, IntPtr bar, Bar parent, IntPtr point, IntPtr root) {
        var name = new System.Text.StringBuilder(128);
        EnumChildWindows(bar, delegate(IntPtr h, IntPtr data) {
            if (GetClassName(h, name, name.Capacity) == 0) return true;
            string cls = name.ToString();
            if (cls != "Start" && cls != "StartButton" && cls != "Button" &&
                cls != "Windows.UI.Composition.DesktopWindowContentBridge" &&
                cls != "Windows.UI.Input.InputSite.WindowClass") return true;
            uint pid;
            GetWindowThreadProcessId(h, out pid);
            if (pid != parent.ExplorerPID || GetAncestor(h, 2) != bar ||
                (cls == "Button" && GetParent(h) != bar)) return true;
            // IsWindowVisible alone ignores empty regions and zero alpha on the parent.
            bool covered = parent.EmptyRegion || parent.AlphaZero || !parent.Visible;
            rows.Add(Inspect(h, cls, "Child", pid, point == h, covered));
            return true;
        }, IntPtr.Zero);
        // An owned top-level Start button is not clipped by its owner's region.
        foreach (var cls in new[] { "Start", "StartButton", "Button" }) {
            var h = IntPtr.Zero;
            while ((h = FindWindowEx(IntPtr.Zero, h, cls, null)) != IntPtr.Zero) {
                if (GetWindow(h, 4) != bar || (cls == "Button" && GetParent(h) != bar)) continue;
                uint pid;
                GetWindowThreadProcessId(h, out pid);
                if (pid == parent.ExplorerPID) rows.Add(Inspect(h, cls, "Owned", pid, root == h, false));
            }
        }
    }
    public static List<Bar> Read() {
        var bars = new List<Bar>();
        Point pt;
        var point = GetCursorPos(out pt) ? WindowFromPoint(pt) : IntPtr.Zero;
        var hit = point == IntPtr.Zero ? IntPtr.Zero : GetAncestor(point, 2);
        foreach (var cls in new[] { "Shell_TrayWnd", "Shell_SecondaryTrayWnd" }) {
            var hwnd = IntPtr.Zero;
            while ((hwnd = FindWindowEx(IntPtr.Zero, hwnd, cls, null)) != IntPtr.Zero) {
                uint pid;
                GetWindowThreadProcessId(hwnd, out pid);
                try {
                    using (var proc = Process.GetProcessById((int)pid)) {
                        if (!String.Equals(proc.ProcessName,"explorer",StringComparison.OrdinalIgnoreCase)) continue;
                    }
                } catch (ArgumentException) { continue; }
                var bar = Inspect(hwnd, cls, "Bar", pid, hit == hwnd, false);
                bars.Add(bar);
                Parts(bars, hwnd, bar, point, hit);
            }
        }
        return bars;
    }
}
'@
}
if ($CheckOnly) {
    [void][PersonalBarProbeV2]::Read()
    return
}
if ($Mode -eq 'Active') {
    Write-Host "Move the pointer to the bottom edge of each screen. Try Win+Tab, Ctrl+Win+D and Ctrl+Win+Left/Right."
    Write-Host "If you created a test desktop, close only that desktop in Task View."
    Write-Host "After Win+Tab, hover the native Start position. Check visually too. Sampling can miss short flashes and DWM thumbnails."
} else {
    Write-Host 'After quitting, check that the Windows taskbar works as before.'
}
$bad = $missing = $samples = $weaker = 0
$seen = @{}
$failures = @{}
$desks = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops'
$last = $null
$maxCount = $changes = 0
$minCount = [int]::MaxValue
$clock = [Diagnostics.Stopwatch]::StartNew()
do {
    $bars = [PersonalBarProbeV2]::Read()
    $primary = $false
    foreach ($b in $bars) {
        if ($b.Name -eq 'Shell_TrayWnd') { $primary = $true }
        $key = "$($b.Kind) $($b.Name)"
        $seen[$key]++
        if ($Mode -eq 'Active') {
            $unexpected = $b.Exposed
            if ($b.Kind -eq 'Bar' -and -not ($b.EmptyRegion -and $b.OwnClip)) { $weaker++ }
        } else {
            $unexpected = $b.OwnClip -or $b.OwnLayer -or $b.HiddenPart
        }
        if ($unexpected) {
            $bad++
            if (-not $failures.ContainsKey($key)) {
                $failures[$key] = $b | Select-Object @{Name='AtMs';Expression={$clock.ElapsedMilliseconds}},*
            }
        }
    }
    if (-not $primary) { $missing++ }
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
Write-Host 'Observations by window class (some builds have no separate Start window)'
$seen.GetEnumerator() | Sort-Object Key | Format-Table Key,Value -AutoSize
$bars | Format-Table Kind,Name,Visible,StyleVisible,EmptyRegion,AlphaZero,HiddenPart,Hit,Exposed -AutoSize -Wrap
if ($failures.Count) {
    Write-Host 'First unexpected observation per class, including transient failures'
    $failures.Values | Format-List *
}
Write-Host "Samples: $samples. Missing primary bar: $missing. Unexpected states: $bad."
if ($maxCount) { Write-Host "Virtual desktop count ranged from $minCount to $maxCount. Current desktop changes observed: $changes." }
if ($weaker) { Write-Warning "No personal region guard in $weaker bar observations. Inspect the monitor visually, especially on pointer contact." }
if ($missing -or $bad) { throw 'Check the above rows and retry after the desktop has settled.' }
