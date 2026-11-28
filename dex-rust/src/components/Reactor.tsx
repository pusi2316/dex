// Purely decorative: the status label carries the state for assistive tech.
// Colour and motion come from the panel's data-state attribute.
export function Reactor() {
  return (
    <div className="reactor" aria-hidden="true">
      <div className="reactor__ticks" />
      <div className="reactor__arc" />
      <div className="reactor__ring" />
      <div className="reactor__core" />
    </div>
  );
}
