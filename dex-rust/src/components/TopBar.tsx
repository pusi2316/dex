import { pad2 } from "../lib/format";
import type { PanelMode } from "../types/dex";

type Props = {
  mode: PanelMode;
  session: number;
  turns: number;
  busy: boolean;
  onNewConversation: () => void;
  onToggleMode: () => void;
};

export function TopBar({ mode, session, turns, busy, onNewConversation, onToggleMode }: Props) {
  const expanded = mode === "expanded";
  const meta = expanded
    ? `SESSION ${pad2(session)} · ${turns} ${turns === 1 ? "TURN" : "TURNS"}`
    : "SYS 0.4 · LINK OK";

  return (
    <div className="topbar">
      <div className="topbar__left">
        <div className="topbar__dot" />
        <span className="topbar__word">D.E.X</span>
        <span className="topbar__meta">{meta}</span>
      </div>
      <div className="topbar__actions">
        <button
          type="button"
          className="icon-button"
          aria-label="New conversation"
          onClick={onNewConversation}
          disabled={busy}
        >
          <svg
            width="14"
            height="14"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.6"
            strokeLinecap="square"
            aria-hidden="true"
          >
            <path d="M12 5v14M5 12h14" />
          </svg>
        </button>
        <button
          type="button"
          className={`icon-button${expanded ? " icon-button--active" : ""}`}
          aria-label={expanded ? "Hide conversation" : "Show conversation"}
          aria-expanded={expanded}
          onClick={onToggleMode}
        >
          <svg
            width="14"
            height="14"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.6"
            strokeLinecap="square"
            aria-hidden="true"
          >
            <path d={expanded ? "M6 15l6-6 6 6" : "M6 9l6 6 6-6"} />
          </svg>
        </button>
      </div>
    </div>
  );
}
