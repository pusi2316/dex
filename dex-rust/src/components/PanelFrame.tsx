import type { ReactNode } from "react";
import type { DexState } from "../types/dex";

type Props = { state: DexState; children: ReactNode };

export function PanelFrame({ state, children }: Props) {
  const paused = state === "idle" || state === "error";

  return (
    <div className={`panel${paused ? " is-paused" : ""}`} data-state={state}>
      <div className="panel__lines" />
      <div className="panel__sweep" />
      <div className="bracket bracket--tl" />
      <div className="bracket bracket--tr" />
      <div className="bracket bracket--bl" />
      <div className="bracket bracket--br" />
      {children}
    </div>
  );
}
