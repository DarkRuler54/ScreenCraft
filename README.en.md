# ScreenCraft

[Deutsch](README.md) · **English** · [Releases](https://github.com/DarkRuler54/ScreenCraft/releases) · [First screenshot](#take-your-first-screenshot) · [Privacy](#privacy) · [Changelog](CHANGELOG.md)

**Free screen capture and image editing for Windows x64.** Press **Print Screen** to start a capture, then add arrows, text, or numbered steps in the editor. Save the result as an image or keep an editable project for later.

ScreenCraft runs locally, with no sign-in, purchase prompts, or telemetry. The interface is in German. This guide uses the German button and menu labels so you can find them on screen.

![ScreenCraft with an empty editor at startup](docs/editor.png)

## Take your first screenshot

1. **Install ScreenCraft.** Download `ScreenCraft-Setup-<version>.exe` from [Releases](https://github.com/DarkRuler54/ScreenCraft/releases). If you're updating, close the running copy first. The installer is unsigned and requires administrator privileges. It installs to Program Files by default.
2. **Capture a region.** Open ScreenCraft and click **Aufnahme** (Capture) in the upper-right corner. Choose **Bild** (Image) and **Bereich** (Region). Enable **Bild im Editor anzeigen** (Show image in editor), click the red button, and drag a rectangle around the area you want to capture.
3. **Edit and save.** ScreenCraft brings the editor to the foreground with your capture selected. Add an arrow, then press **Ctrl+Shift+S** to open the Save As dialog. Choose PNG to share the result or save a ScreenCraft project to edit it later.

If another application already uses **Print Screen**, choose a different shortcut under **Bearbeiten → Einstellungen → Aufnahme** (Edit → Settings → Capture).

If **Print Screen** opens the Windows Snipping Tool, press **Ctrl+Shift+C** from the ScreenCraft editor to start capturing. **Ctrl+N** opens the capture window. No changes to Windows settings are required.

![ScreenCraft capture window with presets and output options](docs/aufnahme.png)

## Features

- **Screen capture.** Capture a region, window, menu, full screen, multiple monitors, or a freehand selection. Scrolling capture stitches together sections of a long page. Results depend on how the target application scrolls.
- **Presets and text recognition.** Set a capture delay, include the mouse pointer, and save your own presets. Windows can recognize text locally when the appropriate OCR language is installed.
- **Editing and annotation.** Add shapes, callouts, text, stamps, and highlights. Crop, resize, or apply effects to an image. Open **Mehr** (More) for additional tools.
- **Animated GIFs.** Record a short sequence without sound, pause it, trim it, or extract individual frames. Recording stops at 3,000 stored frames or 512 MiB of image data, whichever comes first. Choose a smaller GIF width to record for longer.
- **Export and project files.** Export to PNG, JPEG, BMP, GIF, TIFF, WebP, ICO, or TGA. The native `.scraft` format keeps objects editable. This version does not support MP4, audio, or PDF export.

**Pixel selections.** Moving, cutting, or deleting a pixel selection that touches annotations merges the objects into the image. Press **Ctrl+Z** to restore the editable objects. You can also undo the removal of GIF frames.

## Privacy

**Automatic saving and copying are off by default.** With these settings, captures stay in the editor until you choose how to save or share them. Custom presets can write directly to a file or the Windows clipboard. Open **Hilfe → Datenschutz** (Help → Privacy) to review these options and folders. ScreenCraft stores settings for each Windows user in `%LOCALAPPDATA%\ScreenCraft`.

**An editable project can still contain the original image beneath a redaction.** To hide sensitive details, choose **Unschärfe → Abdecken** (Blur → Cover), cover the entire area, and export a flat PNG. Inspect the exported image and share only that PNG. Keep the editable project private.

Read the [privacy guide (German)](DATENSCHUTZ.md) before using ScreenCraft.

## Building from source

You need a Windows x64 PC, the [Rust](https://rustup.rs) toolchain for `x86_64-pc-windows-msvc`, [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the **Desktop development with C++** workload, and a Windows SDK.

The first build downloads the dependencies pinned in `Cargo.lock` and `setup/Cargo.lock`. ScreenCraft's core features work offline.

To build the optimized application and installer, double-click **Setup-erstellen.bat** in the project root. The finished installer appears in `dist`.

To build a development version and test both the app and the installer, run these commands in PowerShell from the project root.

```powershell
cargo build --locked
cargo test --locked
cargo test --manifest-path setup/Cargo.toml --release --locked
```

The [build and release guide (German)](docs/FREIGABE.md) covers testing, source packaging, and unattended installation. The [changelog](CHANGELOG.md) lists changes through version 1.1.2.

## Contributing

When reporting a bug, include your Windows version, display scaling, and the shortest steps that reproduce the problem. Use sample data you created for testing. Keep private screenshots, project files, and settings out of public reports.

## License

ScreenCraft's own source code is available under the [MIT License](LICENSE). See the [third-party notices](THIRD_PARTY_NOTICES.txt) for the licenses that apply to the libraries and embedded fonts.
