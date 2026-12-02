# Xtra-Gme-Emulator-Hub

One front door for emulation. Xtra-Gme-Emulator-Hub is a Windows desktop app that
keeps all your games in one library and opens each one in the right emulator.
Popular emulators install with one click; any other emulator can be added with a
small manifest file.

> **Status: early development (pre-release).** The library, launcher, one-click
> installs for 15 bundled emulators, cover art, and themes work. Cover art for
> disc-based consoles (PS1, PS2, GameCube, Wii, PSP) is not automatic yet.

## What it does

- Scans your ROM folders and builds a game library, with cover art
- Installs emulators for the consoles you pick (downloads are checked against pinned hashes)
- Launches each game in the emulator you choose (per game, per system, or automatic)
- Tracks play time and keeps a log of each launch
- Lets you add any emulator by importing a manifest (you confirm exactly what it will run)
- A three-dots menu on every game: change its icon, pin it to the Home screen, or remove it
  from the library (the file isn't touched, and Settings can restore it)
- Themes, fonts and a loading screen you can change in the Customization tab

## What it does NOT do

Xtra-Gme **does not include, download, or link to** game ROMs/ISOs, BIOS files,
console firmware, or encryption keys. You must supply your own legally obtained
dumps. Some systems (for example PlayStation, Switch, Xbox) need BIOS or key files
before they run; the app tells you which file is missing and where it goes.

## Install (portable)

1. Download the zip from the Releases page and extract it anywhere (for example Downloads).
2. Run `Xtra-Gme-Emulator-Hub.exe`.

Everything stays in that one folder:

```text
Xtra-Gme-Emulator-Hub\
  Xtra-Gme-Emulator-Hub.exe
  Emulators\   each emulator gets its own subfolder (Emulators\mgba\, ...)
  Games\       put your own game files here; scanned every time the app starts
  Data\        the app's own files (library, logs, imported manifests)
```

Requires the WebView2 runtime (included with Windows 11). You can move the whole
folder; your library and play time come with it.

## Adding games

Drag game files (or a folder of them) onto the window. A drop indicator appears, and
the files are copied into the `Games` folder and added to your library. Disc images
that come as a `.cue` sheet bring their `.bin` files along. Anything that isn't a game
file type is skipped, and the message tells you why. You can also just put files in
the `Games` folder yourself and press **Refresh**.

## Adding an emulator manually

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

Output: `release\Xtra-Gme-Emulator-Hub-<version>-win64.zip`, plus a local run copy in
`release\Xtra-Gme-Emulator-Hub\`.

## License

[MIT](LICENSE). Xtra-Gme-Emulator-Hub does not bundle any emulator. Each one is downloaded from
its own official release and stays under its own license. The app does bundle six
open-licensed fonts for its themes; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

## Customization

Open the **Customization** tab to pick a look (Simple, Arcade neon, Classic console,
Handheld LCD, PS1 / Dreamcast), a font for titles and buttons, and extras: color-coded
consoles, scanlines and glow, and a loading screen. Choices are saved in the hub's
`Data` folder.
