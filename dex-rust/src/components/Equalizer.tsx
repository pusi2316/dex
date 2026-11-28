const HEIGHTS = [
  10, 18, 26, 14, 22, 8, 20, 26, 12, 16, 24, 10, 18, 22, 6, 14, 26, 20, 10, 16,
  12, 22, 8, 14,
];

// Decorative: real mic levels would need a recorder event, which is out of scope.
export function Equalizer() {
  return (
    <div className="equalizer" aria-hidden="true">
      {HEIGHTS.map((h, i) => (
        <div
          key={i}
          className="equalizer__bar"
          style={{
            height: h,
            opacity: 0.45 + (h / 26) * 0.55,
            animationDelay: `${(i % 6) * -0.15}s`,
          }}
        />
      ))}
    </div>
  );
}
