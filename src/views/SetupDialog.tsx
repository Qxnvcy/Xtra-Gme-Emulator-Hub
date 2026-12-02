import { useEffect, useMemo, useState, type CSSProperties } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import { formatBytes } from "../format";
import { MAKER_ORDER, makerOf } from "../makers";
import { systemColor } from "../theme/prefs";
import type { EmulatorInfo, InstallProgress } from "../types";
import { queueDownloads, trackInstall } from "../downloads";

interface ConsoleEntry {
  id: string;
  name: string;
  maker: string;
  options: EmulatorInfo[];
}

type Step = "pick" | "review" | "install" | "done";
type Status = { state: "waiting" | "working" | "ok" | "failed"; message?: string };

interface Props {
  emulators: EmulatorInfo[];
  onFinished: () => void;
  onChanged: () => void;
  onOpenGames: () => void;
}

export default function SetupDialog({ emulators, onFinished, onChanged, onOpenGames }: Props) {
  const [step, setStep] = useState<Step>("pick");
  const [dontShow, setDontShow] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [choice, setChoice] = useState<Record<string, string>>({});
  const [status, setStatus] = useState<Record<string, Status>>({});
  const [progress, setProgress] = useState<Record<string, InstallProgress>>({});

  useEffect(() => {
    const unlisten = listen<InstallProgress>("install-progress", (ev) => {
      setProgress((p) => ({ ...p, [ev.payload.id]: ev.payload }));
    });
    return () => {
      void unlisten.then((f) => f());
    };
  }, []);

  // Every console we can set up: some emulator already installed, or one we can
  // download with a pinned hash. Unverified custom sources are left out here.
  const consoles = useMemo<ConsoleEntry[]>(() => {
    const usable = emulators.filter(
      (e) => e.installed || (e.hasSource && !e.unverifiedSource),
    );
    const map = new Map<string, ConsoleEntry>();
    for (const e of usable) {
      e.systems.forEach((s, i) => {
        const c = map.get(s) ?? {
          id: s,
          name: e.systemNames[i] ?? s,
          maker: makerOf(s),
          options: [],
        };
        c.options.push(e);
        map.set(s, c);
      });
    }
    return [...map.values()];
  }, [emulators]);

  const emulatorFor = (c: ConsoleEntry): EmulatorInfo =>
    c.options.find((o) => o.id === choice[c.id]) ?? c.options[0];

  // One entry per emulator to set up, with the consoles it covers.
  const plan = useMemo(() => {
    const byId = new Map<string, { emu: EmulatorInfo; consoles: string[] }>();
    for (const c of consoles) {
      if (!selected.has(c.id)) continue;
      const emu = c.options.find((o) => o.id === choice[c.id]) ?? c.options[0];
      const cur = byId.get(emu.id) ?? { emu, consoles: [] };
      cur.consoles.push(c.name);
      byId.set(emu.id, cur);
    }
    return [...byId.values()];
  }, [consoles, selected, choice]);

  const toInstall = plan.filter((p) => !p.emu.installed);
  const totalBytes = toInstall.reduce((n, p) => n + (p.emu.downloadSize ?? 0), 0);

  const toggle = (id: string) =>
    setSelected((s) => {
      const next = new Set(s);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const runInstall = async (ids: string[]) => {
    setStatus((s) => {
      const next = { ...s };
      ids.forEach((id) => (next[id] = { state: "waiting" }));
      return next;
    });
    setStep("install");
    queueDownloads(
      ids.map((id) => ({ id, name: emulators.find((e) => e.id === id)?.name ?? id })),
    );
    for (const id of ids) {
      setStatus((s) => ({ ...s, [id]: { state: "working" } }));
      let failure: string | null = null;
      await trackInstall(id, async () => {
        try {
          await api.installEmulator(id, false);
        } catch (err) {
          failure = String(err);
          throw err;
        }
      });
      setStatus((s) => ({
        ...s,
        [id]: failure === null ? { state: "ok" } : { state: "failed", message: failure },
      }));
      setProgress((p) => {
        const { [id]: _done, ...rest } = p;
        return rest;
      });
    }
    onChanged();
    setStep("done");
  };

  const isDone = (c: ConsoleEntry) => c.options.some((o) => o.installed);
  const todo = consoles.filter((c) => !isDone(c));
  const done = consoles.filter(isDone);
  const allSelected = todo.length > 0 && todo.every((c) => selected.has(c.id));
  const toggleAll = () =>
    setSelected(allSelected ? new Set() : new Set(todo.map((c) => c.id)));

  const finish = async () => {
    try {
      await api.setSetupDone(dontShow);
    } finally {
      onFinished();
    }
  };

  const failed = plan.filter((p) => status[p.emu.id]?.state === "failed");

  const progressLine = (id: string): string => {
    const p = progress[id];
    if (!p) return "Starting…";
    if (p.stage === "downloading") {
      return p.total > 0
        ? `Downloading ${formatBytes(p.done)} of ${formatBytes(p.total)}`
        : `Downloading ${formatBytes(p.done)}`;
    }
    return p.stage === "extracting" ? "Unpacking…" : "Finishing…";
  };

  return (
    <div className="overlay">
      <div className={`dialog${step === "pick" ? " wide" : ""}`}>
        {step === "pick" && (
          <>
            <div className="dlg-head">
              <div>
                <h2>Set up your emulators</h2>
                <div className="muted">
                  Tick the consoles you play and Xtra-Gme sets up the emulators for
                  you. You can also do this later from the Emulators tab.
                </div>
              </div>
              <button onClick={toggleAll} disabled={todo.length === 0}>{allSelected ? "Deselect all" : "Select all"}</button>
            </div>
            <div className="dlg-body">
              {MAKER_ORDER.map((maker) => {
                const list = todo
                  .filter((c) => c.maker === maker)
                  .sort((a, b) => a.name.localeCompare(b.name));
                if (list.length === 0) return null;
                return (
                  <div key={maker}>
                    <div className="grp">{maker.toUpperCase()}</div>
                    <div className="etiles">
                      {list.map((c) => {
                        const emu = emulatorFor(c);
                        const on = selected.has(c.id);
                        return (
                          <label
                            key={c.id}
                            className={`etile pick ${on ? "on" : ""}`}
                            data-sys={c.id}
                            style={{ "--sys": systemColor(c.id) } as CSSProperties}
                          >
                            <input
                              type="checkbox"
                              className="hid"
                              checked={on}
                              onChange={() => toggle(c.id)}
                            />
                            <span className="tick" aria-hidden="true">✓</span>
                            <div className="etile-head">
                              <span className="etile-name">{c.name}</span>
                              {emu.installed && <span className="badge ok">Installed</span>}
                            </div>
                            <div className="etile-sub">
                              {c.options.length > 1 ? (
                                <select
                                  value={emu.id}
                                  onClick={(e) => e.preventDefault()}
                                  onChange={(e) =>
                                    setChoice((ch) => ({ ...ch, [c.id]: e.target.value }))
                                  }
                                >
                                  {c.options.map((o) => (
                                    <option key={o.id} value={o.id}>
                                      {o.name}
                                    </option>
                                  ))}
                                </select>
                              ) : (
                                <span>{emu.name}</span>
                              )}
                              <span>{emu.version}</span>
                              {!emu.installed && emu.downloadSize ? (
                                <span>· {formatBytes(emu.downloadSize)}</span>
                              ) : null}
                            </div>
                          </label>
                        );
                      })}
                    </div>
                  </div>
                );
              })}
              {done.length > 0 && (
                <div>
                  <div className="grp">ALREADY INSTALLED</div>
                  <div className="etiles">
                    {done
                      .sort((a, b) => a.name.localeCompare(b.name))
                      .map((c) => {
                        const emu = c.options.find((o) => o.installed) ?? c.options[0];
                        return (
                          <div key={c.id} className="etile off" aria-disabled="true">
                            <div className="etile-head">
                              <span className="etile-name">{c.name}</span>
                              <span className="badge ok">Installed</span>
                            </div>
                            <div className="etile-sub">
                              <span>{emu.name}</span>
                              <span>{emu.version}</span>
                            </div>
                          </div>
                        );
                      })}
                  </div>
                </div>
              )}
            </div>
            <div className="dlg-foot">
              <div>
                <div className="muted">
                  {plan.length === 0
                    ? todo.length === 0
                      ? "Everything is already installed"
                      : "Nothing selected yet"
                    : `${plan.length} emulator${plan.length === 1 ? "" : "s"} selected` +
                      (totalBytes > 0 ? ` · about ${formatBytes(totalBytes)} to download` : "")}
                </div>
                <label className="muted">
                  <input
                    type="checkbox"
                    checked={dontShow}
                    onChange={(e) => setDontShow(e.target.checked)}
                  />
                  Don't show this again
                </label>
              </div>
              <span style={{ display: "flex", gap: 8 }}>
                <button onClick={() => void finish()}>Skip for now</button>
                <button
                  className="primary"
                  disabled={plan.length === 0}
                  onClick={() => setStep("review")}
                >
                  Review
                </button>
              </span>
            </div>
          </>
        )}

        {step === "review" && (
          <>
            <h2>Ready to set up</h2>
            <p className="muted">
              Each download comes from the emulator's official release and is
              checked against a pinned SHA-256 before anything is unpacked.
            </p>
            {plan.map((p) => (
              <div key={p.emu.id} className="row">
                <div>
                  <strong>{p.emu.name}</strong>{" "}
                  <span className="muted">{p.emu.version}</span>
                  <div className="muted">For: {p.consoles.join(", ")}</div>
                  {(p.emu.notes || p.emu.missingRequirements.length > 0) && (
                    <div className="muted" style={{ color: "var(--warn)", marginTop: 4 }}>
                      You'll also need:
                      {p.emu.notes && <div>{p.emu.notes}</div>}
                      {p.emu.missingRequirements.map((m) => (
                        <div key={m}>{m}</div>
                      ))}
                    </div>
                  )}
                </div>
                <div style={{ display: "flex", flexDirection: "column", alignItems: "flex-end", gap: 6 }}>
                  <span className={`badge ${p.emu.installed ? "ok" : ""}`}>
                    {p.emu.installed
                      ? "Already installed"
                      : p.emu.downloadSize
                        ? formatBytes(p.emu.downloadSize)
                        : "Download"}
                  </span>
                </div>
              </div>
            ))}
            <p className="muted">
              Game files, BIOS files and firmware are never downloaded for you;
              you supply your own.
            </p>
            <div className="actions" style={{ justifyContent: "space-between" }}>
              <button onClick={() => setStep("pick")}>Back</button>
              {toInstall.length > 0 ? (
                <button
                  className="primary"
                  onClick={() => void runInstall(toInstall.map((p) => p.emu.id))}
                >
                  Install {toInstall.length} emulator{toInstall.length === 1 ? "" : "s"}
                  {totalBytes > 0 ? ` (${formatBytes(totalBytes)})` : ""}
                </button>
              ) : (
                <button className="primary" onClick={() => void finish()}>
                  Finish
                </button>
              )}
            </div>
          </>
        )}

        {(step === "install" || step === "done") && (
          <>
            <h2>{step === "install" ? "Setting things up…" : "All done"}</h2>
            {step === "install" && (
              <p className="muted">
                You don't have to wait. Close this and explore the hub; downloads keep
                going in the background. Track them with the button in the bottom right.
              </p>
            )}
            {plan
              .filter((p) => status[p.emu.id])
              .map((p) => {
                const st = status[p.emu.id];
                return (
                  <div key={p.emu.id} className="row">
                    <div style={{ flex: 1, minWidth: 0 }}>
                      <strong>{p.emu.name}</strong>
                      {st.state === "working" && (
                        <div style={{ marginTop: 6 }}>
                          <progress
                            style={{ width: "100%" }}
                            value={
                              progress[p.emu.id]?.stage === "downloading"
                                ? progress[p.emu.id].done
                                : undefined
                            }
                            max={progress[p.emu.id]?.total || undefined}
                          />
                          <div className="muted">{progressLine(p.emu.id)}</div>
                        </div>
                      )}
                      {st.state === "failed" && (
                        <div className="muted" style={{ color: "var(--danger)" }}>
                          {st.message}
                        </div>
                      )}
                    </div>
                    <span
                      className={`badge ${
                        st.state === "ok" ? "ok" : st.state === "failed" ? "bad" : ""
                      }`}
                    >
                      {st.state === "ok"
                        ? "Installed"
                        : st.state === "failed"
                          ? "Failed"
                          : st.state === "working"
                            ? "Installing"
                            : "Waiting"}
                    </span>
                  </div>
                );
              })}
            {step === "install" && (
              <div className="actions">
                <button className="primary" onClick={() => void finish()}>
                  Close and explore the hub
                </button>
              </div>
            )}
            {step === "done" && (
              <>
                <p className="muted">
                  Next, put your own game files in the Games folder. They'll show
                  up in your Library after a scan (it also runs every time the app
                  starts).
                </p>
                <div className="actions" style={{ justifyContent: "space-between" }}>
                  <button onClick={onOpenGames}>Open Games folder</button>
                  <span style={{ display: "flex", gap: 8 }}>
                    {failed.length > 0 && (
                      <button
                        onClick={() => void runInstall(failed.map((p) => p.emu.id))}
                      >
                        Retry {failed.length} failed
                      </button>
                    )}
                    <button className="primary" onClick={() => void finish()}>
                      Finish
                    </button>
                  </span>
                </div>
              </>
            )}
          </>
        )}
      </div>
    </div>
  );
}
