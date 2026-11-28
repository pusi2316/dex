import { useDex } from "../hooks/useDex";
import { useElapsed } from "../hooks/useElapsed";
import type { DexState } from "../types/dex";
import { CommandInput } from "./CommandInput";
import { Equalizer } from "./Equalizer";
import { PanelFrame } from "./PanelFrame";
import { Reactor } from "./Reactor";
import { ReplyLine } from "./ReplyLine";
import { TopBar } from "./TopBar";

const STATUS_LABEL: Record<DexState, string> = {
  idle: "◇ STANDBY",
  listening: "▲ LISTENING",
  transcribing: "◆ TRANSCRIBING",
  thinking: "◆ THINKING",
  speaking: "◆ SPEAKING",
  error: "✕ ERROR",
};

function formatElapsed(seconds: number): string {
  const mm = String(Math.floor(seconds / 60)).padStart(2, "0");
  const ss = String(seconds % 60).padStart(2, "0");
  return `T+${mm}:${ss}`;
}

export function CompactPanel() {
  const { state, lastReply, lastError, busy, sendText, reset } = useDex();
  const active = state !== "idle" && state !== "error";
  const elapsed = useElapsed(active, state);

  const label =
    state === "error" && lastError
      ? `${STATUS_LABEL.error} · ${lastError.stage.toUpperCase()}`
      : STATUS_LABEL[state];

  return (
    <PanelFrame state={state}>
      <TopBar onNewConversation={reset} disabled={busy} />
      <div className="main">
        <Reactor />
        <div className="readout">
          <div className="status">
            <span className="status__label" role="status">
              {label}
            </span>
            {active && <span className="status__time">{formatElapsed(elapsed)}</span>}
          </div>
          {state === "listening" && <Equalizer />}
          <ReplyLine text={lastReply?.text} withEqualizer={state === "listening"} />
        </div>
      </div>
      <CommandInput onSubmit={sendText} disabled={busy} />
    </PanelFrame>
  );
}
