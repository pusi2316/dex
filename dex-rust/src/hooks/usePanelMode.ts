import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { PanelMode } from "../types/dex";

export function usePanelMode() {
  const [mode, setMode] = useState<PanelMode>("compact");

  async function toggle() {
    const next: PanelMode = mode === "compact" ? "expanded" : "compact";
    try {
      // Resize first so the new layout never renders into a window that is too small.
      await invoke("set_panel_mode", { mode: next });
      setMode(next);
    } catch (err) {
      console.error("[dex] set_panel_mode failed:", err);
    }
  }

  return { mode, toggle };
}
