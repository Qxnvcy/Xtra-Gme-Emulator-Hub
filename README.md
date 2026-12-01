# Xtra-Gme Emulator

One front door for emulation. Xtra-Gme is a Windows desktop app that keeps all your
games in one library and opens each one in the right emulator. Popular emulators are
set up for you; any other emulator can be added with a small manifest file.

> **Status: early development (Stage 1).** The library, launcher, and emulator
> manifests work. Automatic emulator downloads and the full list of bundled
> emulators are coming in later stages.

## What it does

- Scans your ROM folders and builds a game library
- Launches each game in the emulator you choose (per game, per system, or automatic)
- Tracks play time and keeps a log of each launch
- Lets you add any emulator by importing a manifest (you confirm exactly what it will run)

## What it does NOT do

Xtra-Gme **does not include, download, or link to** game ROMs/ISOs, BIOS files,
console firmware, or encryption keys. You must supply your own legally obtained
dumps. Some systems (for example PlayStation, Switch, Xbox) need BIOS or key files
before they run; the app tells you which file is missing and where it goes.

## Install (portable)

1. Download the zip from the Releases page and extract it anywhere (for example Downloads).
2. Run `Xtra-Gme Emulator.exe`.

Everything stays in that one folder:

```text
Xtra-Gme\
  Xtra-Gme Emulator.exe
  Emulators\   each emulator gets its own subfolder (Emulators\mgba\, ...)
  Games\       put your own game files here; scanned every time the app starts
  Data\        the app's own files (library, logs, imported manifests)
```

Requires the WebView2 runtime (included with Windows 11). You can move the whole
folder; your library and play time come with it.

## Adding an emulator manually (Stage 1)

1. Open the **Emulators** tab and click **Open Emulators folder**.
2. Copy the emulator's files into its subfolder (shown in the app) so the
   executable named in the manifest sits directly inside it.
3. The emulator should now show **Installed**.

To add a new emulator, import a manifest (see CONTRIBUTING.md for the format).

## Building from source

Requirements: Node.js 20+, Rust (stable, MSVC), Visual Studio Build Tools with the
"Desktop development with C++" workload, WebView2 (included with Windows 11).

```powershell
npm install
npm run tauri dev           # run in development
.\scripts\package.ps1       # build and make the portable zip
```

Output: `release\Xtra-Gme-<version>-win64.zip`, plus a local run copy in `release\Xtra-Gme\`.

## License

[MIT](LICENSE). Xtra-Gme does not bundle any emulator. Each one is downloaded from
its own official release and stays under its own license. The app does bundle six
open-licensed fonts for its themes; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

## Customization

Open the **Customization** tab to pick a look (Simple, Arcade neon, Classic console,
Handheld LCD, PS1 / Dreamcast), a font for titles and buttons, and extras: color-coded
consoles, scanlines and glow, and a loading screen. Choices are saved in the hub's
`Data` folder.
