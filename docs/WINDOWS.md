# RustGambit for Windows

## Download and run

1. Use an Intel or AMD x64 PC with Windows 11 or Windows 10 version 2004 or newer. Use a local desktop with current graphics drivers and OpenGL 2.0 or newer. This release is unsigned.
2. Open the [Windows release](https://github.com/jeremilie/RustGambit/releases/tag/windows-v2.0.0). Download **RustGambit-2.0.0-Windows-x64.zip** under Assets. The automatic source archives do not contain a runnable app.
3. To check the download, open PowerShell in the download folder and run the command below. Compare the result with the SHA-256 in the release notes. If it differs, discard the file.
4. Right-click the ZIP, choose **Extract All**, and open the extracted RustGambit folder. Keep the files together. Double-click **rustgambit.exe**. You do not need Rust, Python, administrator rights or a separate engine installation.

```powershell
Get-FileHash .\RustGambit-2.0.0-Windows-x64.zip -Algorithm SHA256
```

## First analysis

To start screen analysis with both overlays enabled, run `./rustgambit.exe --analyze` from the extracted folder. Opening the app normally keeps capture off until you select a control.

Open a practice board or a saved game where engine use is allowed. Keep the full 2D board visible on your primary monitor. Click **Start analysis**. The panel lists up to three candidate moves with matching arrows. **Show evaluation** opens a draggable score bar from White’s perspective. Hide both displays to stop capture. The app processes the screen locally.

If detection fails, open the board settings and choose **Select area…**. Drag around the 64 squares without surrounding labels or controls. Check orientation and side to move. For a position in progress, enter its FEN and apply it. Try one monitor at 100% scale if the arrows are offset.

## Troubleshooting and updates

- If SmartScreen warns about an unknown publisher, verify the download and follow your device policy. Keep protection enabled.
- If the window will not open, update your graphics driver and try a local desktop session. For a missing VCRUNTIME or MSVCP DLL, install the [Microsoft x64 Visual C++ runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe).
- For engine errors, confirm that **stockfish.exe** is next to **rustgambit.exe**. An existing STOCKFISH_PATH environment variable overrides this copy. Remove the override or set it to a compatible UCI executable.
- To update, close the app and extract a new release into a fresh folder. To uninstall, close it and delete its extracted folder.

## Source and verification

The [release source](https://github.com/jeremilie/RustGambit/tree/windows-v2.0.0) includes the Rust code, lockfile and build scripts. Stockfish 19 runs as a separate UCI process. The Stockfish-source directory includes the corresponding upstream source, build instructions, authors and GPL text. See LICENSE, THIRD_PARTY_NOTICES.md and licenses for additional terms.

To build from a checkout, install stable x64 MSVC Rust, Visual Studio C++ Build Tools with the Windows SDK, and PowerShell 7. Run these commands in PowerShell 7 from the repository root. Packaging downloads and verifies the official Stockfish archive. Use a clear interactive desktop at 100% scale for the last check, which opens a sample board and checks both overlay windows.

```powershell
./scripts/package-windows.ps1
./scripts/test-windows.ps1 -Zip (Get-Item dist/*Windows-x64.zip).FullName -Desktop
```

The hosted Windows desktop check uses `-Desktop -SoftwareGL` so a runner without a working OpenGL driver can retry with checksum-verified Mesa in the temporary test folder. The distributed ZIP uses your graphics driver.
