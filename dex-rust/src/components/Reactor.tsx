type Props = { expanded?: boolean };

// Purely decorative: the status label carries the state for assistive tech.
// Colour and motion come from the panel's data-state attribute.
export function Reactor({ expanded = false }: Props) {
  return (
    <div className={`reactor${expanded ? " reactor--expanded" : ""}`} aria-hidden="true">
      <div className="reactor__ticks" />
      <div className="reactor__arc" />
      {expanded && <div className="reactor__dashed" />}
      <div className="reactor__ring" />
      <div className="reactor__core" />
    </div>
  );
}
