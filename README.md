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

## Building from source

Requirements: Node.js 20+, Rust (stable, MSVC), Visual Studio Build Tools with the
"Desktop development with C++" workload, WebView2 (included with Windows 11).

```powershell
npm install
npm run tauri dev      # run in development
npm run tauri build    # produce the Windows installer / exe
```

Output: `src-tauri\target\release\xtra-gme-emulator.exe` and an installer under
`src-tauri\target\release\bundle\nsis\`.

## Adding an emulator manually (Stage 1)

1. Copy the emulator's files into `%AppData%\Xtra-Gme\emulators\<id>\` so that the
   executable named in the manifest sits directly inside that folder.
2. Open **Emulators** in the app; it should show **Installed**.

To add a new emulator, import a manifest (see CONTRIBUTING.md for the format).

## License

Not yet chosen.
