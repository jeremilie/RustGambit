# Run in PowerShell 7 from a Windows x64 checkout.
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/.."
if (!$IsWindows -or (rustc -vV) -notcontains 'host: x86_64-pc-windows-msvc') {
    throw 'Use PowerShell 7 and the x86_64-pc-windows-msvc Rust toolchain.'
}
cargo build --release --locked
if ($LASTEXITCODE) { throw 'Release build failed' }
$metadata = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Cannot read dependency metadata' }
$version = ($metadata.packages | Where-Object id -eq $metadata.resolve.root).version
$work = New-Item -ItemType Directory (Join-Path $env:TEMP ([guid]::NewGuid()))
try {
    $app = New-Item -ItemType Directory "$work/RustGambit"
    $licenses = New-Item -ItemType Directory "$app/licenses"
    Copy-Item target/release/rustgambit.exe, LICENSE, THIRD_PARTY_NOTICES.md, docs/WINDOWS.md $app
    Copy-Item assets/fonts/OFL.txt "$licenses/Geist-OFL.txt"
    foreach ($crate in $metadata.packages) {
        if (!$crate.source) { continue }
        $dir = Split-Path $crate.manifest_path
        $dest = New-Item -ItemType Directory "$licenses/$($crate.name)-$($crate.version)"
        "$($crate.name) $($crate.version) $($crate.license) $($crate.repository)" | Set-Content "$dest/component.txt"
        Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match '^(LICENSE|LICENCE|COPYING|NOTICE|COPYRIGHT)' | Copy-Item -Destination $dest
        if ($crate.license_file) { Copy-Item (Join-Path $dir $crate.license_file) $dest }
    }
    $url = 'https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-windows-x86-64-universal.zip'
    Invoke-WebRequest $url -OutFile "$work/engine.zip"
    if ((Get-FileHash "$work/engine.zip").Hash -ne '3c8bf1f9ea66a09350a40df4f632288285ac206d99f33ab5842c408fc30b48a7') {
        throw 'Stockfish 19 archive checksum mismatch'
    }
    Expand-Archive "$work/engine.zip" $work -Force
    Move-Item "$work/stockfish/stockfish-windows-x86-64-universal.exe" "$app/stockfish.exe"
    Move-Item "$work/stockfish" "$app/Stockfish-source"
    New-Item -ItemType Directory dist -Force | Out-Null
    $zip = "dist/RustGambit-$version-Windows-x64.zip"
    Compress-Archive $app $zip -Force
    $hash = (Get-FileHash $zip).Hash.ToLowerInvariant()
    "$hash  $(Split-Path $zip -Leaf)" | Set-Content "$zip.sha256" -Encoding ascii
    Write-Host "$zip SHA256 $hash"
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force
}
