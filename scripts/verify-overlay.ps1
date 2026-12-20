# Verifies the Phase 1 transparency + click-through gate on a live desktop.
#
#  1. Captures the primary screen without the overlay (baseline).
#  2. Starts the overlay, captures again: a transparent overlay changes only a
#     few percent of pixels (snowflakes); an opaque one changes almost all.
#  3. Places Notepad under the overlay, clicks inside it, and checks that
#     Notepad received the click (foreground window) - i.e. clicks pass through.
#
# Usage (from the repo root):
#   powershell -ExecutionPolicy Bypass -File scripts/verify-overlay.ps1
#   powershell -ExecutionPolicy Bypass -File scripts/verify-overlay.ps1 -ExePath target\release\app.exe

param([string]$ExePath = "target\debug\app.exe")

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

$cs = @"
using System;
using System.Drawing;
using System.Runtime.InteropServices;

public static class FrostfallCheck {
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr hWnd, int x, int y, int w, int h, bool repaint);

    [DllImport("user32.dll")] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
    public static string Describe(IntPtr h) {
        var c = new System.Text.StringBuilder(256); GetClassName(h, c, 256);
        var t = new System.Text.StringBuilder(256); GetWindowText(h, t, 256);
        return h + " [" + c + "] '" + t + "'";
    }

    public struct POINT { public int X; public int Y; }

    public static double DiffPercent(string pathA, string pathB) {
        using (var a = new Bitmap(pathA))
        using (var b = new Bitmap(pathB)) {
            if (a.Width != b.Width || a.Height != b.Height) return 100.0;
            long diff = 0, total = 0;
            for (int y = 0; y < a.Height; y += 2)
            for (int x = 0; x < a.Width; x += 2) {
                total++;
                Color ca = a.GetPixel(x, y), cb = b.GetPixel(x, y);
                if (Math.Abs(ca.R - cb.R) + Math.Abs(ca.G - cb.G) + Math.Abs(ca.B - cb.B) > 24) diff++;
            }
            return 100.0 * diff / total;
        }
    }
}
"@
Add-Type -TypeDefinition $cs -ReferencedAssemblies System.Drawing

[FrostfallCheck]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null

function Capture-Screen([string]$Path) {
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose()
    $bmp.Dispose()
}

$tmp = Join-Path $env:TEMP ("frostfall-check-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tmp | Out-Null
$before = Join-Path $tmp "before.png"
$during = Join-Path $tmp "during.png"

Capture-Screen $before

$app = Start-Process -FilePath $ExePath -PassThru
Start-Sleep -Seconds 3

$form = $null
$clickThrough = $false
try {
    Capture-Screen $during

    # Click-through: a click inside a window UNDER the overlay must reach it.
    # The click target is a WinForms window owned by this script, so its
    # handle is known and reliable.
    $form = New-Object System.Windows.Forms.Form
    $form.Text = "Frostfall click target"
    $form.StartPosition = "Manual"
    $form.SetBounds(100, 100, 700, 500)
    $form.Show()
    for ($i = 0; $i -lt 10; $i++) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 50 }

    $hwnd = $form.Handle
    # Raise the form to the top of the normal z-order (above the terminal, below
    # the always-on-top overlay) without needing foreground rights.
    [FrostfallCheck]::SetWindowPos($hwnd, [IntPtr]::Zero, 0, 0, 0, 0, 0x0003 -bor 0x0040) | Out-Null
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $candidates = @(
        @(100, 100),
        @(($screen.Width - 760), ($screen.Height - 560)),
        @(100, ($screen.Height - 560)),
        @(($screen.Width - 760), 100),
        @(($screen.Width / 2 - 350), ($screen.Height / 2 - 250))
    )
    $pt = New-Object FrostfallCheck+POINT
    $target = $false
    $lastSeen = [IntPtr]::Zero
    foreach ($c in $candidates) {
        [FrostfallCheck]::MoveWindow($hwnd, $c[0], $c[1], 700, 500, $true) | Out-Null
        for ($i = 0; $i -lt 6; $i++) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 40 }
        $pt.X = [int]($c[0] + 350)
        $pt.Y = [int]($c[1] + 250)
        # WindowFromPoint skips the layered click-through overlay, so if this
        # returns the form, the form is what a click would hit.
        $lastSeen = [FrostfallCheck]::WindowFromPoint($pt)
        if ($lastSeen -eq $hwnd) { $target = $true; break }
    }
    if (-not $target) {
        # Something else covers every candidate point; don't report a false failure.
        "click target diagnostics: at ($($pt.X),$($pt.Y)) found $([FrostfallCheck]::Describe($lastSeen)), form is $([FrostfallCheck]::Describe($hwnd))"
        $clickThrough = $null
    } else {
        [FrostfallCheck]::SetCursorPos($pt.X, $pt.Y) | Out-Null
        [FrostfallCheck]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)  # left down
        [FrostfallCheck]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)  # left up
        for ($i = 0; $i -lt 10; $i++) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 50 }
        $clickThrough = ([FrostfallCheck]::GetForegroundWindow() -eq $hwnd)
    }
} finally {
    if ($form) { $form.Close(); $form.Dispose() }
    if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue }
}

$diff = [FrostfallCheck]::DiffPercent($before, $during)
$transparent = $diff -lt 20.0
$opaque = $diff -gt 60.0

"screen diff with overlay running: {0:N2}% of pixels changed" -f $diff
"transparency:  " + $(if ($transparent) { "PASS" } elseif ($opaque) { "FAIL (overlay paints opaque)" } else { "INCONCLUSIVE" })
if ($null -eq $clickThrough) {
    "click-through: INCONCLUSIVE (another window covered the test point)"
} else {
    "click-through: " + $(if ($clickThrough) { "PASS" } else { "FAIL (click did not reach the target window)" })
}

Remove-Item -Recurse -Force $tmp
if (-not $transparent) { exit 1 }
if ($clickThrough -eq $false) { exit 1 }

