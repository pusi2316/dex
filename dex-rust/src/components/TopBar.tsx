import { pad2 } from "../lib/format";
import type { PanelMode } from "../types/dex";

type Props = {
  mode: PanelMode;
  session: number;
  turns: number;
  busy: boolean;
  onNewConversation: () => void;
  onToggleMode: () => void;
  onMinimize: () => void;
  onQuit: () => void;
};

type IconProps = { path: string };

function Icon({ path }: IconProps) {
  return (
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
      <path d={path} />
    </svg>
  );
}

export function TopBar({
  mode,
  session,
  turns,
  busy,
  onNewConversation,
  onToggleMode,
  onMinimize,
  onQuit,
}: Props) {
  const expanded = mode === "expanded";
  const meta = expanded
    ? `SESSION ${pad2(session)} · ${turns} ${turns === 1 ? "TURN" : "TURNS"}`
    : "SYS 0.4 · LINK OK";

  // The bar doubles as the window's title bar: with no native frame, this is
  // where you grab the window. Tauri only drags from elements carrying the
  // attribute, so the children are made click-through in CSS.
  return (
    <div className="header">
      <div className="topbar" data-tauri-drag-region>
        <div className="topbar__left" data-tauri-drag-region>
          <div className="topbar__dot" />
          <span className="topbar__word">D.E.X</span>
          <span className="topbar__meta">{meta}</span>
        </div>
        <div className="topbar__actions">
          <button
            type="button"
            className="icon-button"
            aria-label="Minimize"
            onClick={onMinimize}
          >
            <Icon path="M6 12h12" />
          </button>
          <button
            type="button"
            className="icon-button icon-button--danger"
            aria-label="Quit Dex"
            onClick={onQuit}
          >
            <Icon path="M12 3v8M6.3 7.2a8 8 0 1 0 11.4 0" />
          </button>
        </div>
      </div>
      <div className="toolbar">
        <button
          type="button"
          className="icon-button"
          aria-label="New conversation"
          onClick={onNewConversation}
          disabled={busy}
        >
          <Icon path="M12 5v14M5 12h14" />
        </button>
        <button
          type="button"
          className={`icon-button${expanded ? " icon-button--active" : ""}`}
          aria-label={expanded ? "Hide conversation" : "Show conversation"}
          aria-expanded={expanded}
          onClick={onToggleMode}
        >
          <Icon path={expanded ? "M6 15l6-6 6 6" : "M6 9l6 6 6-6"} />
        </button>
      </div>
    </div>
  );
}
