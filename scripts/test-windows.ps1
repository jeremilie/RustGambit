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
        foreach ($button in 1,3) {
            $xy = (($rect.Height - 48) -shl 16) + [int]($rect.Width * $button / 4)
            foreach ($msg in 512,513,514) {
                [void][DesktopCheck]::PostMessage($panel,$msg,[int]($msg -eq 513),$xy)
                Start-Sleep -Milliseconds 150
            }
            if ($button -eq 1) { Wait-Window 'RustGambit · Moves' }
            else { Wait-Window 'RustGambit · Evaluation' }
        }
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
