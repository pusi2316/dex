import { pad2 } from "../lib/format";
import type { DexError, DexState, Reply } from "../types/dex";
import { Equalizer } from "./Equalizer";
import { Reactor } from "./Reactor";
import { ReplyLine } from "./ReplyLine";

const STATUS_LABEL: Record<DexState, string> = {
  idle: "◇ STANDBY",
  listening: "▲ LISTENING",
  transcribing: "◆ TRANSCRIBING",
  thinking: "◆ THINKING",
  speaking: "◆ SPEAKING",
  error: "✕ ERROR",
};

function formatElapsed(seconds: number): string {
  return `T+${pad2(Math.floor(seconds / 60))}:${pad2(seconds % 60)}`;
}

type Props = {
  state: DexState;
  elapsed: number;
  lastReply: Reply | null;
  lastError: DexError | null;
};

export function CompactBody({ state, elapsed, lastReply, lastError }: Props) {
  const active = state !== "idle" && state !== "error";
  const listening = state === "listening";
  const label =
    state === "error" && lastError
      ? `${STATUS_LABEL.error} · ${lastError.stage.toUpperCase()}`
      : STATUS_LABEL[state];

  return (
    <div className="main">
      <Reactor />
      <div className="readout">
        <div className="status">
          <span className="status__label" role="status">
            {label}
          </span>
          {active && <span className="status__time">{formatElapsed(elapsed)}</span>}
        </div>
        {listening && <Equalizer />}
        <ReplyLine text={lastReply?.text} withEqualizer={listening} />
      </div>
    </div>
  );
}
