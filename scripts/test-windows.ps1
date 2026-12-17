param([Parameter(Mandatory)][string]$Zip, [switch]$Desktop, [switch]$SoftwareGL)
$ErrorActionPreference = 'Stop'
$work = New-Item -ItemType Directory "$env:TEMP/RustGambit test $([guid]::NewGuid())"
$previous = $env:STOCKFISH_PATH
$previousDriver = $env:GALLIUM_DRIVER
$previousSoftware = $env:LIBGL_ALWAYS_SOFTWARE
try {
    if ((Get-FileHash $Zip).Hash -ne (Get-Content "$Zip.sha256").Split(' ')[0]) { throw 'Invalid package hash' }
    Expand-Archive $Zip $work
    $app = "$work/RustGambit"
    $exe = "$app/rustgambit.exe"
    $env:STOCKFISH_PATH = "$app/stockfish.exe"
    cargo test --locked --release -- --ignored
    if ($LASTEXITCODE) { throw 'Stockfish integration failed' }
    Remove-Item Env:STOCKFISH_PATH
    $png = (Resolve-Path "$PSScriptRoot/../tests/fixtures/black_selection.png").Path
    $check = Start-Process $exe -WorkingDirectory $work -ArgumentList ('"' + $png + '"') -PassThru -RedirectStandardOutput "$work/out.txt" -RedirectStandardError "$work/error.txt"
    if (!$check.WaitForExit(30000)) { $check.Kill(); throw 'PNG analysis timed out' }
    Get-Content "$work/error.txt"
    $lines = Get-Content "$work/out.txt"
    $lines
    if ($check.ExitCode -ne 0 -or !($lines -match 'flipped=')) { throw 'PNG analysis failed' }
    if (@($lines -match '^[a-h][1-8][a-h][1-8]').Count -lt 3) { throw 'Missing ranked moves' }
    if ($Desktop) {
        Add-Type -AssemblyName System.Windows.Forms
        Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class DesktopCheck {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    private static extern IntPtr FindWindow(string cls, string title);
    public static IntPtr Find(string title) { return FindWindow(null, title); }
    [DllImport("user32.dll")]
    public static extern bool GetClientRect(IntPtr hwnd, out System.Drawing.Rectangle rect);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hwnd, int msg, int key, int pos);
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")]
    public static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }
}
'@
        $board = [Windows.Forms.Form]::new()
        $board.FormBorderStyle = 'None'
        $board.StartPosition = 'Manual'
        $board.Location = [Drawing.Point]::new(10,40)
        $board.BackgroundImage = [Drawing.Image]::FromFile($png)
        $board.ClientSize = $board.BackgroundImage.Size
        $board.Show()
        $board.Refresh()
        function Start-Panel {
            $process = Start-Process $exe -WorkingDirectory $work -PassThru -RedirectStandardError "$work/gui.log"
            if ($process.WaitForExit(2500)) { Get-Content "$work/gui.log" | Out-Host }
            return $process
        }
        $gui = Start-Panel
        if ($gui.HasExited -and $SoftwareGL) {
            # Hosted Windows desktops may lack an OpenGL driver. Keep Mesa out of the release.
            Write-Host 'Retrying desktop test with Mesa llvmpipe'
            $url = 'https://github.com/pal1000/mesa-dist-win/releases/download/26.3.1/mesa3d-26.3.1-release-msvc.7z'
            Invoke-WebRequest $url -OutFile "$work/mesa.7z"
            if ((Get-FileHash "$work/mesa.7z").Hash -ne '64e84cf13d67dd354640bf443ed0445e6a83afd06a5729f0750b3744d633b3f1') {
                throw 'Mesa checksum mismatch'
            }
            7z e "$work/mesa.7z" "-o$app" x64/opengl32.dll x64/libgallium_wgl.dll -y | Out-Host
            if ($LASTEXITCODE) { throw 'Mesa extraction failed' }
            $env:GALLIUM_DRIVER = "llvmpipe"
            $env:LIBGL_ALWAYS_SOFTWARE = "true"
            $gui = Start-Panel
        }
        function Save-Screen {
            # Kept as a CI artifact to show what the desktop looked like when the check failed.
            $shot = [Drawing.Bitmap]::new(1024, 768)
            $g = [Drawing.Graphics]::FromImage($shot)
            $g.CopyFromScreen(0, 0, 0, 0, $shot.Size)
            New-Item -ItemType Directory -Force "$PSScriptRoot/../dist/diagnostics" | Out-Null
            $shot.Save("$PSScriptRoot/../dist/diagnostics/desktop.png")
            $g.Dispose(); $shot.Dispose()
            Copy-Item "$work/gui.log" "$PSScriptRoot/../dist/diagnostics/" -ErrorAction SilentlyContinue
            Copy-Item "$env:LOCALAPPDATA/RustGambit/rustgambit.log" "$PSScriptRoot/../dist/diagnostics/" -ErrorAction SilentlyContinue
        }
        function Wait-Window($title) {
            for ($i = 0; $i -lt 200; $i++) {
                [Windows.Forms.Application]::DoEvents()
                if ($gui.HasExited) { Get-Content "$work/gui.log" | Out-Host; throw "GUI exited with $($gui.ExitCode)" }
                $handle = [DesktopCheck]::Find($title)
                if ($handle -ne 0) { Write-Host "Found $title"; return $handle }
                Start-Sleep -Milliseconds 100
            }
            Save-Screen
            throw "Window missing: $title"
        }
        $panel = Wait-Window 'RustGambit'
        # Windows picks the panel position. Keep it clear of the board so detection can see every square.
        $place = [DesktopCheck+RECT]::new()
        [void][DesktopCheck]::GetWindowRect($panel,[ref]$place)
        Write-Host "Panel opened at $($place.Left),$($place.Top) to $($place.Right),$($place.Bottom); board at 10,40 to $(10 + $board.Width),$(40 + $board.Height); screen $([Windows.Forms.Screen]::PrimaryScreen.Bounds)"
        $left = $board.Right + 20
        if (![DesktopCheck]::SetWindowPos($panel, [IntPtr]::Zero, $left, 40, 0, 0, 0x0001 -bor 0x0004 -bor 0x0010)) { throw 'Could not move panel' }
        [void][DesktopCheck]::GetWindowRect($panel,[ref]$place)
        Write-Host "Panel moved to $($place.Left),$($place.Top) to $($place.Right),$($place.Bottom)"
        Start-Sleep -Seconds 2
        $rect = [Drawing.Rectangle]::Empty
        if (![DesktopCheck]::GetClientRect($panel,[ref]$rect)) { throw 'Missing panel' }
        # Under software OpenGL a frame can take longer than egui's click window, so a click
        # can be dropped. Send press and release together and click again only if nothing happened.
        function Click-Until($button, $title, $started) {
            $xy = (($rect.Height - 48) -shl 16) + [int]($rect.Width * $button / 4)
            for ($attempt = 1; $attempt -le 4; $attempt++) {
                [void][DesktopCheck]::PostMessage($panel,512,0,$xy)
                Start-Sleep -Milliseconds 150
                [void][DesktopCheck]::PostMessage($panel,513,1,$xy)
                [void][DesktopCheck]::PostMessage($panel,514,0,$xy)
                for ($i = 0; $i -lt 200; $i++) {
                    [Windows.Forms.Application]::DoEvents()
                    if ($gui.HasExited) { Get-Content "$work/gui.log" | Out-Host; throw "GUI exited with $($gui.ExitCode)" }
                    if ([DesktopCheck]::Find($title) -ne 0 -or (& $started)) { return Wait-Window $title }
                    Start-Sleep -Milliseconds 100
                }
                Write-Host "No response to click for $title after attempt $attempt"
            }
            Save-Screen
            throw "Window missing: $title"
        }
        # Analysis has started once Stockfish runs, even if the first lines are still on their way.
        [void](Click-Until 1 'RustGambit · Moves' { [bool](Get-Process stockfish -ErrorAction SilentlyContinue) })
        [void](Click-Until 3 'RustGambit · Evaluation' { $false })
        # Close the panel explicitly. The process also owns two topmost overlays.
        if (![DesktopCheck]::PostMessage($panel, 0x0010, 0, 0)) { throw "WM_CLOSE failed" }
        if (!$gui.WaitForExit(10000) -or $gui.ExitCode) { throw 'GUI did not exit cleanly' }
    }
} finally {
    if ($gui -and !$gui.HasExited) { $gui.Kill(); $gui.WaitForExit() }
    if ($board) { $board.BackgroundImage.Dispose(); $board.Dispose() }
    $env:STOCKFISH_PATH = $previous
    $env:GALLIUM_DRIVER = $previousDriver
    $env:LIBGL_ALWAYS_SOFTWARE = $previousSoftware
    Remove-Item -LiteralPath $work -Recurse -Force
}
