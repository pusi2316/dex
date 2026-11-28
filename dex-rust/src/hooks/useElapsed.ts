import { useEffect, useState } from "react";

// Seconds since `resetKey` last changed while `running`; the interval only
// exists during active states so an idle panel does no work.
export function useElapsed(running: boolean, resetKey: string): number {
  const [seconds, setSeconds] = useState(0);

  useEffect(() => {
    setSeconds(0);
    if (!running) return;

    const started = Date.now();
    const id = setInterval(
      () => setSeconds(Math.floor((Date.now() - started) / 1000)),
      1000,
    );
    return () => clearInterval(id);
  }, [running, resetKey]);

  return seconds;
}
