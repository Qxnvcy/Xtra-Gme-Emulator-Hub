import { useState } from "react";
import type { ChooseEmulator, Game } from "../types";

interface Props {
  game: Game;
  choose: ChooseEmulator;
  onPick: (emulatorId: string, remember: boolean) => void;
  onClose: () => void;
}

/** "More than one emulator can play this. Which one?" with a recommendation. */
export default function ChooseEmulatorDialog({ game, choose, onPick, onClose }: Props) {
  const recommended = choose.options.find((o) => o.recommended) ?? choose.options[0];
  const [selected, setSelected] = useState(recommended.id);
  const [remember, setRemember] = useState(false);

  return (
    <div className="overlay" onClick={onClose}>
      <div
        className="dialog"
        style={{ width: "min(480px, 100%)" }}
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-labelledby="choose-emu-title"
      >
        <h2 id="choose-emu-title">Choose an emulator</h2>
        <p>
          More than one emulator can play <strong>{game.title}</strong> (
          {choose.systemName}). Which one do you want to use?
        </p>

        <div style={{ display: "grid", gap: 8 }}>
          {choose.options.map((o) => (
            <label
              key={o.id}
              className={`etile pick ${selected === o.id ? "on" : ""}`}
              style={{ minHeight: 0 }}
            >
              <input
                type="radio"
                className="hid"
                name="emulator"
                checked={selected === o.id}
                onChange={() => setSelected(o.id)}
              />
              <span className="tick" aria-hidden="true">✓</span>
              <div className="etile-head">
                <span className="etile-name">{o.name}</span>
                <span className="muted">{o.version}</span>
                {o.recommended && <span className="badge ok">Recommended</span>}
              </div>
              <div className="etile-sub">{o.reason}</div>
            </label>
          ))}
        </div>

        <label className="muted" style={{ display: "flex", gap: 6, alignItems: "center", marginTop: 12 }}>
          <input
            type="checkbox"
            checked={remember}
            onChange={(e) => setRemember(e.target.checked)}
          />
          Always use this one for {choose.systemName} (you can change it in Settings)
        </label>

        <div className="actions">
          <button onClick={onClose}>Cancel</button>
          <button className="primary" onClick={() => onPick(selected, remember)}>
            Play
          </button>
        </div>
      </div>
    </div>
  );
}
