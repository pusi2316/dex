import { invoke } from "@tauri-apps/api/core";
import { useDex } from "../hooks/useDex";
import { useElapsed } from "../hooks/useElapsed";
import { usePanelMode } from "../hooks/usePanelMode";
import { CommandInput } from "./CommandInput";
import { CompactBody } from "./CompactBody";
import { ExpandedBody } from "./ExpandedBody";
import { PanelFrame } from "./PanelFrame";
import { TopBar } from "./TopBar";

const minimize = () => invoke("minimize_panel").catch((e) => console.error("[dex] minimize failed:", e));
const quit = () => invoke("quit_app").catch((e) => console.error("[dex] quit failed:", e));

export function Panel() {
  const dex = useDex();
  const { mode, toggle } = usePanelMode();
  const active = dex.state !== "idle" && dex.state !== "error";
  const elapsed = useElapsed(active, dex.state);

  // The log and the draft in CommandInput survive a mode switch because both
  // live above or beside the part that changes, so neither is remounted.
  return (
    <PanelFrame state={dex.state} mode={mode}>
      <TopBar
        mode={mode}
        session={dex.session}
        turns={dex.turns}
        busy={dex.busy}
        onNewConversation={dex.reset}
        onToggleMode={toggle}
        onMinimize={minimize}
        onQuit={quit}
      />
      {mode === "compact" ? (
        <CompactBody
          state={dex.state}
          elapsed={elapsed}
          lastReply={dex.lastReply}
          lastError={dex.lastError}
        />
      ) : (
        <ExpandedBody
          state={dex.state}
          log={dex.log}
          meta={dex.lastMeta}
          lastError={dex.lastError}
        />
      )}
      <CommandInput onSubmit={dex.sendText} disabled={dex.busy} />
    </PanelFrame>
  );
}
