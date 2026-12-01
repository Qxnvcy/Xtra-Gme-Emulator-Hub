# Contributing

## Emulator manifests

An emulator is described by one JSON file. Bundled manifests live in `manifests/`.
Users can also drop or import their own.

```json
{
  "id": "mgba",
  "name": "mGBA",
  "version": "0.10.x",
  "systems": ["gb", "gbc", "gba"],
  "source": null,
  "exe": "mGBA.exe",
  "launch": ["{rom}"],
  "extensions": { "gb": ["gb"], "gbc": ["gbc"], "gba": ["gba"] },
  "requires": []
}
```

Rules (enforced by the app when it loads a manifest):

- `id`: lowercase `a-z 0-9 _ -`, up to 64 characters. It is used as a folder name.
- `exe`: a relative path inside the install folder ending in `.exe`. No `..`, no drive letters.
- `launch`: a list where each element is **one** argument. Only the placeholders
  `{rom}` (game path) and `{install_dir}` are allowed. At least one `{rom}`. There is
  no shell, so don't write quoting or `&&`.
- `source.url`: `https://` only. `archive` is `zip` or `7z`.
- `requires`: BIOS/firmware/key files the emulator needs. `file` is a bare name, or
  a pattern with `*` (such as `*.bin`) when any file of that kind will do;
  `folder` is relative to the install folder. `note` is shown to the user.
- `create_files`: empty files created after install (for example `portable.txt`
  to keep the emulator's data inside its own folder).

To be merged into the **bundled** set, a manifest must:

- point at the emulator's official upstream release,
- pin `source.sha256`,
- not include or link to ROMs, BIOS files, firmware, keys, or sites hosting them.

Pull requests that add such links will be closed.

Emulators that have been removed from GitHub or taken down after legal action
(for example the Nintendo Switch emulators) are not accepted into the bundled
set. Users can still add any emulator they obtain themselves with
**Emulators > Import manifest**.
