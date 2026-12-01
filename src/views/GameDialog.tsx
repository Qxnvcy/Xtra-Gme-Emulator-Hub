import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import { formatLastPlayed, formatPlaytime } from "../format";
import type { EmulatorInfo, Game } from "../types";
import Cover from "./Cover";

interface Props {
  game: Game;
  emulators: EmulatorInfo[];
  onClose: () => void;
  onPlay: (id: number) => void;
  onChanged: () => void;
  onError: (msg: string) => void;
  coverVersion: number;
}

export default function GameDialog({
  game,
  emulators,
  onClose,
  onPlay,
  onChanged,
  onError,
  coverVersion,
}: Props) {
  const [log, setLog] = useState("");
  const options = emulators.filter((e) => e.systems.includes(game.system));

  const loadLog = useCallback(async () => {
    try {
      setLog(await api.readGameLog(game.id));
    } catch (err) {
      onError(String(err));
    }
  }, [game.id, onError]);

  useEffect(() => {
    void loadLog();
  }, [loadLog]);

  const changeEmulator = async (value: string) => {
    try {
      await api.setGameEmulator(game.id, value === "" ? null : value);
      onChanged();
    } catch (err) {
      onError(String(err));
    }
  };

  return (
    <div className="overlay" onClick={onClose}>
      <div className="dialog" onClick={(e) => e.stopPropagation()}>
        <h2>{game.title}</h2>
        <div style={{ maxWidth: 260 }}>
          <Cover game={game} version={coverVersion} />
        </div>
        <dl className="kv">
          <dt>System</dt>
          <dd>{game.systemName}</dd>
          <dt>File</dt>
          <dd>
            <code>{game.path}</code>
          </dd>
          <dt>Play time</dt>
          <dd>{formatPlaytime(game.playSeconds)}</dd>
          <dt>Last played</dt>
          <dd>{formatLastPlayed(game.lastPlayed)}</dd>
          <dt>Emulator</dt>
          <dd>
            <select
              value={game.emulatorOverride ?? ""}
              onChange={(e) => void changeEmulator(e.target.value)}
            >
              <option value="">Automatic</option>
              {options.map((e) => (
                <option key={e.id} value={e.id}>
                  {e.name}
                  {e.installed ? "" : " (not installed)"}
                </option>
              ))}
            </select>
          </dd>
        </dl>

        <h3>Last launch log</h3>
        <pre className="log">{log}</pre>

        <div className="actions">
          <button onClick={() => void loadLog()}>Reload log</button>
          <button onClick={onClose}>Close</button>
          <button className="primary" onClick={() => onPlay(game.id)}>
            Play
          </button>
        </div>
      </div>
    </div>
  );
}
