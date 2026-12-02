/// Human-readable name for a system id. Unknown ids (e.g. from a custom
/// manifest) are shown as-is, so custom systems still work.
pub fn display_name(id: &str) -> String {
    let name = match id {
        "nes" => "NES",
        "snes" => "Super Nintendo",
        "genesis" => "Sega Genesis",
        "mastersystem" => "Sega Master System",
        "gb" => "Game Boy",
        "gbc" => "Game Boy Color",
        "gba" => "Game Boy Advance",
        "n64" => "Nintendo 64",
        "nds" => "Nintendo DS",
        "3ds" => "Nintendo 3DS",
        "psp" => "PlayStation Portable",
        "ps1" => "PlayStation",
        "ps2" => "PlayStation 2",
        "ps3" => "PlayStation 3",
        "gamecube" => "GameCube",
        "wii" => "Wii",
        "switch" => "Nintendo Switch",
        "xbox" => "Xbox",
        "xbox360" => "Xbox 360",
        "wiiu" => "Wii U",
        "atari2600" => "Atari 2600",
        other => other,
    };
    name.to_string()
}
