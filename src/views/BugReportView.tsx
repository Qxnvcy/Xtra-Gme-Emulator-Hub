import { useEffect, useState } from "react";
import { api } from "../api";
import type { AppInfo } from "../types";

interface Props {
  onError: (msg: string) => void;
  onInfo: (msg: string) => void;
}

/** Fill in a bug report here; it opens as a ready-made GitHub issue. */
export default function BugReportView({ onError, onInfo }: Props) {
  const [title, setTitle] = useState("");
  const [what, setWhat] = useState("");
  const [steps, setSteps] = useState("");
  const [withInfo, setWithInfo] = useState(true);
  const [info, setInfo] = useState<AppInfo | null>(null);

  useEffect(() => {
    api.getAppInfo().then(setInfo).catch(() => undefined);
  }, []);

  const infoLine = info ? `Xtra-Gme-Emulator-Hub ${info.version} · ${info.os}` : "";

  const body = () =>
    [
      "**What happened?**",
      what.trim() || "(describe the problem)",
      "",
      "**How can it be reproduced?**",
      steps.trim() || "(steps to reproduce)",
      ...(withInfo && infoLine ? ["", "**App info**", infoLine] : []),
    ].join("\n");

  const send = async () => {
    if (!title.trim()) {
      onError("Give the bug a short title first.");
      return;
    }
    try {
      await api.openBugReport(title.trim(), body());
      onInfo("Opened GitHub in your browser. Review it there and press Submit.");
    } catch (err) {
      onError(String(err));
    }
  };

  return (
    <>
      <h2>Report a bug</h2>
      <p className="muted">
        Fill this in and it opens as a new issue on GitHub with the text already
        written. You read it and press Submit there; nothing is sent from here.
        You need a free GitHub account.
      </p>

      <div className="bugform">
        <label>
          <strong>Short title</strong>
          <input
            type="text"
            value={title}
            maxLength={200}
            placeholder="e.g. Cemu won't launch Wii U games"
            onChange={(e) => setTitle(e.target.value)}
          />
        </label>
        <label>
          <strong>What happened?</strong>
          <textarea
            rows={4}
            value={what}
            placeholder="What did you see? Any error message?"
            onChange={(e) => setWhat(e.target.value)}
          />
        </label>
        <label>
          <strong>How can we make it happen again?</strong>
          <textarea
            rows={4}
            value={steps}
            placeholder="1. Click… 2. Then…"
            onChange={(e) => setSteps(e.target.value)}
          />
        </label>
        <label className="switchrow">
          <input
            type="checkbox"
            checked={withInfo}
            onChange={(e) => setWithInfo(e.target.checked)}
          />
          <span>
            <strong>Include the app version and Windows version</strong>
            <br />
            <span className="muted">
              {infoLine || "Loading…"}. No file paths, names or game list are included.
            </span>
          </span>
        </label>
      </div>

      <div className="toolbar" style={{ marginTop: 14 }}>
        <button className="primary" onClick={() => void send()}>
          Open GitHub issue
        </button>
        <button onClick={() => void api.openIssuesPage().catch((e) => onError(String(e)))}>
          See existing issues
        </button>
      </div>
    </>
  );
}
