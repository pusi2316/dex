import type { DexState } from "../types/dex";

type NodeStatus = "done" | "active" | "pending" | "failed";

const STAGES = ["STT", "VAULT", "BRAIN", "SPEAK"];

// Which node a backend error stage belongs to; unknown stages blame the brain.
const ERROR_NODE: Record<string, number> = { transcribe: 0, router: 2, chat: 2, speak: 3 };

function nodeStatuses(state: DexState, errorStage?: string): NodeStatus[] {
  switch (state) {
    case "transcribing":
      return ["active", "pending", "pending", "pending"];
    case "thinking":
      return ["done", "active", "active", "pending"];
    case "speaking":
      return ["done", "done", "done", "active"];
    case "error": {
      const failed = ERROR_NODE[errorStage ?? ""] ?? 2;
      return STAGES.map((_, i) => (i < failed ? "done" : i === failed ? "failed" : "pending"));
    }
    default:
      return ["pending", "pending", "pending", "pending"];
  }
}

type Props = { state: DexState; errorStage?: string };

export function StageTracker({ state, errorStage }: Props) {
  const statuses = nodeStatuses(state, errorStage);

  return (
    <div className="stages" role="group" aria-label="Pipeline stages">
      <div className="stages__track" aria-hidden="true">
        {statuses.map((status, i) => (
          <div key={STAGES[i]} className="stages__segment">
            <div className={`node node--${status}`} />
            {i < statuses.length - 1 && (
              <div
                className={`stages__line${status === "done" ? " stages__line--filled" : ""}`}
              />
            )}
          </div>
        ))}
      </div>
      <div className="stages__labels">
        {statuses.map((status, i) => (
          <span key={STAGES[i]} className={`stages__label stages__label--${status}`}>
            {STAGES[i]}
            <span className="sr-only"> {status}</span>
          </span>
        ))}
      </div>
    </div>
  );
}
