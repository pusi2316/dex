type Props = { onNewConversation: () => void; disabled: boolean };

export function TopBar({ onNewConversation, disabled }: Props) {
  return (
    <div className="topbar">
      <div className="topbar__left">
        <div className="topbar__dot" />
        <span className="topbar__word">D.E.X</span>
        <span className="topbar__meta">SYS 0.4 · LINK OK</span>
      </div>
      <div className="topbar__actions">
        <button
          type="button"
          className="icon-button"
          aria-label="New conversation"
          onClick={onNewConversation}
          disabled={disabled}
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
      </div>
    </div>
  );
}
