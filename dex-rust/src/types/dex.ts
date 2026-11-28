export type DexState =
  | "idle"
  | "listening"
  | "transcribing"
  | "thinking"
  | "speaking"
  | "error";

export type Transcript = {
  text: string;
  source: "voice" | "typed";
  at: string;
};

export type Reply = {
  text: string;
  at: string;
  model: string;
  latencyMs: number;
};

export type DexError = { stage: string; message: string };

export type PanelMode = "compact" | "expanded";
