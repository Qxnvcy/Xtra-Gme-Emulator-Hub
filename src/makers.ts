// Which company made each console. Used to group the emulator lists.
const MAKER: Record<string, string> = {
  nes: "Nintendo",
  snes: "Nintendo",
  gb: "Nintendo",
  gbc: "Nintendo",
  gba: "Nintendo",
  n64: "Nintendo",
  nds: "Nintendo",
  "3ds": "Nintendo",
  gamecube: "Nintendo",
  wii: "Nintendo",
  wiiu: "Nintendo",
  switch: "Nintendo",
  ps1: "Sony",
  ps2: "Sony",
  ps3: "Sony",
  psp: "Sony",
  genesis: "Sega",
  mastersystem: "Sega",
  xbox: "Microsoft",
  xbox360: "Microsoft",
  atari2600: "Atari",
};

export const MAKER_ORDER = ["Nintendo", "Sony", "Sega", "Microsoft", "Atari", "Other"];

export function makerOf(system: string): string {
  return MAKER[system] ?? "Other";
}
