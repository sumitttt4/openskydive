/** The cursor under its canopy: the picture behind "Let go of the mouse." */
const rad = (degrees: number) => (degrees * Math.PI) / 180;
// Rounded, so the server and the browser draw exactly the same path.
const at = (radius: number, angle: number) =>
  `${(200 + radius * Math.cos(rad(angle)) * 0.86).toFixed(1)} ${(272 + radius * Math.sin(rad(angle))).toFixed(1)}`;
const CELLS = ["#f2622c", "#ff8a4d", "#f2622c", "#fff4ea", "#f2622c", "#ff8a4d", "#f2622c"];
const FROM = -151, STEP = 122 / 7;

export function Parachute() {
  return (
    <svg className="chute" viewBox="0 0 400 420" aria-hidden>
      <g className="chuteSway">
        {Array.from({ length: 8 }, (_, i) => (
          <path key={i} d={`M${at(178, FROM + STEP * i)}L200 296`} stroke="#fff" strokeWidth="1.6" opacity=".8" fill="none" />
        ))}
        {CELLS.map((color, i) => {
          const a = FROM + STEP * i, b = a + STEP, m = (a + b) / 2;
          return <path key={i} fill={color} stroke={color}
            d={`M${at(243, a)}Q${at(256, m)} ${at(243, b)}L${at(178, b)}Q${at(192, m)} ${at(178, a)}Z`} />;
        })}
        <path transform="translate(188 288) scale(4.4)" fill="#11161b" stroke="#fff" strokeWidth="1.7" strokeLinejoin="round"
          d="M3 2 3 22 8.2 17.2 11.6 24.8 15.2 23.2 11.9 15.8 19 15.6Z" />
      </g>
    </svg>
  );
}
