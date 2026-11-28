import { useEffect, useRef } from "react";
import { formatClock } from "../lib/format";
import type { LogEntry } from "../hooks/useDex";

type Props = { entries: LogEntry[] };

export function Log({ entries }: Props) {
  const bottomRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ block: "end" });
  }, [entries]);

  return (
    <>
      <div className="log-head" aria-hidden="true">
        <span>LOG</span>
        <div className="log-head__rule" />
        <span>↓ LIVE</span>
      </div>
      <div className="log" role="log" aria-label="Conversation">
        {entries.length === 0 && <p className="log__empty">no conversation yet</p>}
        {entries.map((entry) => (
          <div key={entry.id} className={`log__entry log__entry--${entry.role}`}>
            <span className="log__meta">
              {formatClock(entry.at)} · {entry.role === "user" ? "YOU" : "DEX"}
              {entry.source && ` · ${entry.source.toUpperCase()}`}
            </span>
            <p className="log__body">{entry.text}</p>
          </div>
        ))}
        <div ref={bottomRef} />
      </div>
    </>
  );
}
