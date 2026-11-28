export function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

// `at` is an ISO timestamp from Rust; the log shows local HH:MM:SS.
export function formatClock(at: string): string {
  const d = new Date(at);
  if (Number.isNaN(d.getTime())) return "--:--:--";
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;
}

export function formatModel(model: string | undefined): string {
  if (!model || model === "none") return "—";
  const known = ["sonnet", "haiku", "opus"].find((name) => model.includes(name));
  return (known ?? model).toUpperCase();
}

export function formatLatency(ms: number | undefined): string {
  return ms === undefined ? "—" : `${(ms / 1000).toFixed(1)} S`;
}
