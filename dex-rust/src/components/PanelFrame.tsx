import type { ReactNode } from "react";
import type { DexState, PanelMode } from "../types/dex";

type Props = { state: DexState; mode: PanelMode; children: ReactNode };

export function PanelFrame({ state, mode, children }: Props) {
  const paused = state === "idle" || state === "error";
  const classes = ["panel", `panel--${mode}`, paused ? "is-paused" : ""].join(" ");

  return (
    <div className={classes} data-state={state}>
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
