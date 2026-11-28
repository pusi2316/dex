import { useEffect, useRef } from "react";
import { listen } from "@tauri-apps/api/event";

export function useDexEvent<T>(event: string, handler: (payload: T) => void) {
  // The listener is registered once per event name; the ref lets it call the
  // latest handler without re-subscribing on every render.
  const handlerRef = useRef(handler);
  useEffect(() => {
    handlerRef.current = handler;
  });

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    listen<T>(event, (e) => {
      console.log("[dex]", event, e.payload);
      handlerRef.current(e.payload);
    })
      .then((fn) => {
        // listen() is async: if cleanup already ran (StrictMode remount, panel
        // closed), unlisten right away or the listener would leak.
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch((err) => console.error("[dex] listen failed:", event, err));

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [event]);
}
