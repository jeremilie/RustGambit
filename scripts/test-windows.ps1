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
    public static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")]
    public static extern bool ClientToScreen(IntPtr hwnd, ref System.Drawing.Point point);
    [DllImport("user32.dll")]
    public static extern IntPtr WindowFromPoint(System.Drawing.Point point);
    [DllImport("user32.dll")]
    public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hwnd, int msg, int key, int pos);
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
        function Wait-Window($title) {
            for ($i = 0; $i -lt 200; $i++) {
                [Windows.Forms.Application]::DoEvents()
                if ($gui.HasExited) { Get-Content "$work/gui.log" | Out-Host; throw "GUI exited with $($gui.ExitCode)" }
                $handle = [DesktopCheck]::Find($title)
                if ($handle -ne 0) { Write-Host "Found $title"; return $handle }
                Start-Sleep -Milliseconds 100
            }
            throw "Window missing: $title"
        }
        $panel = Wait-Window 'RustGambit'
        # Leave the whole fixture visible and bring the panel above the runner console.
        if (![DesktopCheck]::SetWindowPos($panel, [IntPtr]::Zero, ($board.Right + 20), 40, 0, 0, 1)) {
            throw 'Cannot position the panel beside the test board'
        }
        Start-Sleep -Seconds 2
        $previousPointer = [Windows.Forms.Cursor]::Position
        foreach ($button in 1,3) {
            # A posted WM_MOUSEMOVE alone leaves the system pointer outside the button.
            $rect = [Drawing.Rectangle]::Empty
            if (![DesktopCheck]::GetClientRect($panel,[ref]$rect)) { throw 'Missing panel' }
            $point = [Drawing.Point]::new([int]($rect.Width * $button / 4), $rect.Height - 48)
            if (![DesktopCheck]::ClientToScreen($panel,[ref]$point)) { throw 'Cannot locate button' }
            [Windows.Forms.Cursor]::Position = $point
            Start-Sleep -Milliseconds 350
            if ([DesktopCheck]::WindowFromPoint([Windows.Forms.Cursor]::Position) -ne $panel) {
                throw "Panel is obscured at $point"
            }
            [DesktopCheck]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
            try { Start-Sleep -Milliseconds 150 }
            finally { [DesktopCheck]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
            if ($button -eq 1) { Wait-Window 'RustGambit · Moves' }
            else { Wait-Window 'RustGambit · Evaluation' }
        }
        # Close the panel explicitly. The process also owns two topmost overlays.
        if (![DesktopCheck]::PostMessage($panel, 0x0010, 0, 0)) { throw "WM_CLOSE failed" }
        if (!$gui.WaitForExit(10000) -or $gui.ExitCode) { throw 'GUI did not exit cleanly' }
    }
} finally {
    if ($previousPointer) { [Windows.Forms.Cursor]::Position = $previousPointer }
    if ($gui -and !$gui.HasExited) { $gui.Kill(); $gui.WaitForExit() }
    if ($board) { $board.BackgroundImage.Dispose(); $board.Dispose() }
    $env:STOCKFISH_PATH = $previous
    $env:GALLIUM_DRIVER = $previousDriver
    $env:LIBGL_ALWAYS_SOFTWARE = $previousSoftware
    Remove-Item -LiteralPath $work -Recurse -Force
}
