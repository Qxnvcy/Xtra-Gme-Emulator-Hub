import { useSyncExternalStore } from "react";
import { listen } from "@tauri-apps/api/event";
import type { InstallProgress } from "./types";

export type DownloadState = "waiting" | "working" | "ok" | "failed";

export interface DownloadItem {
  id: string;
  name: string;
  state: DownloadState;
  done: number;
  total: number;
  stage: string;
  message?: string;
  batch: number;
}

let items: DownloadItem[] = [];
let batch = 0;
let started = false;
const subs = new Set<() => void>();

const emit = () => {
  items = items.slice();
  subs.forEach((f) => f());
};

const patch = (id: string, p: Partial<DownloadItem>) => {
  items = items.map((i) => (i.id === id ? { ...i, ...p } : i));
  emit();
};

/** Start listening to install progress once, for the life of the app. */
export function startDownloadTracking() {
  if (started) return;
  started = true;
  void listen<InstallProgress>("install-progress", (ev) => {
    const { id, stage, done, total } = ev.payload;
    if (items.some((i) => i.id === id && i.state === "working"))
      patch(id, { stage, done, total });
  });
}

/** Add emulators to the download list as waiting. */
export function queueDownloads(list: { id: string; name: string }[]) {
  const active = items.some((i) => i.state === "waiting" || i.state === "working");
  if (!active) batch += 1;
  const ids = new Set(list.map((l) => l.id));
  items = [
    ...list.map((l) => ({
      id: l.id,
      name: l.name,
      state: "waiting" as DownloadState,
      done: 0,
      total: 0,
      stage: "",
      batch,
    })),
    ...items.filter((i) => !ids.has(i.id)),
  ];
  emit();
}

/** Run one install and keep its state in the list. */
export async function trackInstall(id: string, run: () => Promise<unknown>) {
  patch(id, { state: "working", done: 0, total: 0, stage: "" });
  try {
    await run();
    patch(id, { state: "ok", stage: "" });
  } catch (err) {
    patch(id, { state: "failed", message: String(err) });
  }
}

/** Remove finished and failed entries (running ones stay). */
export function clearDownloads() {
  items = items.filter((i) => i.state === "waiting" || i.state === "working");
  emit();
}

const subscribe = (f: () => void) => {
  subs.add(f);
  return () => subs.delete(f);
};

export const useDownloads = () => useSyncExternalStore(subscribe, () => items);

/** 0..1 across the current batch of downloads. */
export function overallProgress(list: DownloadItem[]): number {
  const cur = Math.max(0, ...list.map((i) => i.batch));
  const mine = list.filter((i) => i.batch === cur);
  if (mine.length === 0) return 0;
  const sum = mine.reduce((n, i) => {
    if (i.state === "ok" || i.state === "failed") return n + 1;
    if (i.state === "working" && i.total > 0) return n + Math.min(i.done / i.total, 0.99);
    return n;
  }, 0);
  return sum / mine.length;
}
