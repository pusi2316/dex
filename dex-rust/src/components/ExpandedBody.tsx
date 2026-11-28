import { formatLatency, formatModel } from "../lib/format";
import type { LogEntry } from "../hooks/useDex";
import type { DexError, DexState } from "../types/dex";
import { Log } from "./Log";
import { Reactor } from "./Reactor";
import { StageTracker } from "./StageTracker";

type ReadoutProps = { label: string; value: string; isState?: boolean };

function Readout({ label, value, isState = false }: ReadoutProps) {
  const valueClass = isState
    ? "readout-item__value status__label"
    : "readout-item__value readout-item__value--plain";

  return (
    <div className="readout-item">
      <span className="readout-item__label">{label}</span>
      <span className={valueClass}>{value}</span>
    </div>
  );
}

type Props = {
  state: DexState;
  log: LogEntry[];
  meta: { model: string; latencyMs: number } | null;
  lastError: DexError | null;
};

export function ExpandedBody({ state, log, meta, lastError }: Props) {
  return (
    <>
      <div className="expanded-top">
        <div className="readouts">
          <Readout label="MODEL" value={formatModel(meta?.model)} />
          <Readout label="LATENCY" value={formatLatency(meta?.latencyMs)} />
        </div>
        <Reactor expanded />
        <div className="readouts readouts--right">
          <Readout label="STATE" value={state.toUpperCase()} isState />
          {/* No retrieval exists yet; this fills in when the RAG pipeline lands. */}
          <Readout label="CONTEXT" value="—" />
        </div>
      </div>
      <StageTracker state={state} errorStage={lastError?.stage} />
      <Log entries={log} />
    </>
  );
}
