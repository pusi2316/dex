import { useState, useRef, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useDexEvent } from "../hooks/useDexEvent";
import type { DexError, DexState, Reply, Transcript } from "../types/dex";

type ChatMessage = { role: "user" | "assistant"; text: string };

const BUSY_STATES: DexState[] = ["transcribing", "thinking", "speaking"];

export function ChatUI() {
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [input, setInput] = useState("");
  const [sending, setSending] = useState(false);
  const [dexState, setDexState] = useState<DexState>("idle");
  const [lastError, setLastError] = useState<DexError | null>(null);
  const bottomRef = useRef<HTMLDivElement>(null);

  const busy = sending || BUSY_STATES.includes(dexState);

  function addMessage(role: ChatMessage["role"], text: string) {
    setMessages((prev) => [...prev, { role, text }]);
  }

  useDexEvent<DexState>("dex://state", setDexState);
  useDexEvent<Transcript>("dex://transcript", (t) => {
    setLastError(null);
    addMessage("user", t.text);
  });
  useDexEvent<Reply>("dex://reply", (r) => addMessage("assistant", r.text));
  useDexEvent<DexError>("dex://error", setLastError);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages]);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    const text = input.trim();
    if (!text || busy) return;

    setInput("");
    setSending(true);

    try {
      await invoke("process_text", { text });
    } catch (err) {
      addMessage("assistant", `Error: ${err}`);
    } finally {
      setSending(false);
    }
  }

  return (
    <div style={{ maxWidth: "800", margin: "0 auto" }}>
      <div
        style={{
          height: 500,
          overflowY: "auto",
          border: "1px solid #ccc",
          padding: 12,
        }}
      >
        {messages.map((m, i) => (
          <div
            key={i}
            style={{
              margin: "6px 0",
              textAlign: m.role === "user" ? "right" : "left",
            }}
          >
            <strong>{m.role === "user" ? "You" : "Dex"}:</strong> {m.text}
          </div>
        ))}
        <div ref={bottomRef} />
      </div>
      <div style={{ marginTop: 8, fontSize: 12, opacity: 0.7 }}>
        state: {dexState}
        {lastError && ` · error in ${lastError.stage}: ${lastError.message}`}
      </div>
      <form
        onSubmit={handleSubmit}
        style={{ display: "flex", gap: 8, marginTop: 8 }}
      >
        <input
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder="Type a message..."
          style={{ flex: 1 }}
          disabled={busy}
        />
        <button type="submit" disabled={busy}>
          {busy ? "..." : "Send"}
        </button>
      </form>
    </div>
  );
}
