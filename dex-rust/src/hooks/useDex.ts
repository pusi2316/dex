import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useDexEvent } from "./useDexEvent";
import type { DexError, DexState, Reply, Transcript } from "../types/dex";

export type LogEntry = {
  id: number;
  role: "user" | "dex";
  text: string;
  at: string;
  source?: Transcript["source"];
};

const BUSY_STATES: DexState[] = ["transcribing", "thinking", "speaking"];

let nextLogId = 0;

export function useDex() {
  const [state, setState] = useState<DexState>("idle");
  const [log, setLog] = useState<LogEntry[]>([]);
  const [lastReply, setLastReply] = useState<Reply | null>(null);
  // Kept across turns (unlike lastReply) so the readouts don't blank while thinking.
  const [lastMeta, setLastMeta] = useState<{ model: string; latencyMs: number } | null>(null);
  const [lastError, setLastError] = useState<DexError | null>(null);
  const [sending, setSending] = useState(false);
  const [session, setSession] = useState(1);

  const busy = sending || BUSY_STATES.includes(state);
  const turns = log.filter((entry) => entry.role === "user").length;

  function addEntry(entry: Omit<LogEntry, "id">) {
    setLog((prev) => [...prev, { ...entry, id: nextLogId++ }]);
  }

  useDexEvent<DexState>("dex://state", setState);
  useDexEvent<Transcript>("dex://transcript", (t) => {
    setLastError(null);
    setLastReply(null);
    addEntry({ role: "user", text: t.text, at: t.at, source: t.source });
  });
  useDexEvent<Reply>("dex://reply", (r) => {
    setLastReply(r);
    setLastMeta({ model: r.model, latencyMs: r.latencyMs });
    addEntry({ role: "dex", text: r.text, at: r.at });
  });
  useDexEvent<DexError>("dex://error", setLastError);

  async function sendText(text: string) {
    if (busy) return;
    setSending(true);
    try {
      await invoke("process_text", { text });
    } catch (err) {
      addEntry({ role: "dex", text: `Error: ${err}`, at: new Date().toISOString() });
    } finally {
      setSending(false);
    }
  }

  // A reset mid-turn would let the pending reply land in an emptied history.
  async function reset() {
    if (busy) return;
    try {
      await invoke("reset_conversation");
    } catch (err) {
      console.error("[dex] reset failed:", err);
      return;
    }
    setLog([]);
    setLastReply(null);
    setLastMeta(null);
    setLastError(null);
    setSession((s) => s + 1);
  }

  return { state, log, lastReply, lastMeta, lastError, busy, session, turns, sendText, reset };
}
