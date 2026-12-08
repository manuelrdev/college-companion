import icon from "../../assets/branding/college-companion.svg";

export function Brand({ compact = false }: { compact?: boolean }) {
  return (
    <div className={`brand ${compact ? "compact" : ""}`}>
      <img src={icon} alt="" />
      <span className="brand-school-mark" aria-hidden="true">
        <svg
          viewBox="0 0 40 40"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.3"
          strokeLinejoin="round"
          strokeLinecap="round"
        >
          <path d="m5 11 15-6 15 6-15 6-15-6Z" />
          <path d="m13 14 7 3 7-3v6c-4 2-10 2-14 0v-6ZM35 11v9" />
          <path d="M20 26c-4-4-9-5-14-4v12c6-1 10 0 14 4 4-4 8-5 14-4V22c-5-1-10 0-14 4Zm0 0v12" />
        </svg>
      </span>
      <span>
        College<span className="brand-second">Companion</span>
      </span>
    </div>
  );
}

export function Constellation({ large = false }: { large?: boolean }) {
  return (
    <svg
      className={`constellation ${large ? "large" : ""}`}
      viewBox="0 0 240 210"
      fill="none"
      aria-hidden="true"
    >
      <defs>
        <radialGradient id={large ? "halo-large" : "halo"}>
          <stop stopColor="var(--accent-primary)" stopOpacity=".14" />
          <stop offset="1" stopColor="var(--accent-primary)" stopOpacity="0" />
        </radialGradient>
      </defs>
      <circle
        cx="120"
        cy="105"
        r="100"
        fill={`url(#${large ? "halo-large" : "halo"})`}
      />
      <g stroke="var(--text-muted)" strokeOpacity=".48" strokeWidth="1">
        <path d="M39 117L80 63L133 88L184 48L201 128L150 159L94 147L80 63M39 117L94 147L133 88L150 159M133 88L201 128M184 48L133 88" />
      </g>
      <g fill="var(--accent-primary)">
        <circle cx="80" cy="63" r="4" />
        <circle cx="133" cy="88" r="6" />
        <circle cx="94" cy="147" r="3.5" />
      </g>
      <g fill="var(--accent-secondary)">
        <circle cx="39" cy="117" r="3" />
        <circle cx="184" cy="48" r="3.5" />
        <circle cx="150" cy="159" r="4.5" />
      </g>
      <circle cx="201" cy="128" r="3.5" fill="var(--accent-secondary)" />
      <circle
        cx="133"
        cy="88"
        r="12"
        stroke="var(--accent-primary)"
        strokeOpacity=".18"
      />
      <circle
        cx="150"
        cy="159"
        r="9"
        stroke="var(--accent-secondary)"
        strokeOpacity=".12"
      />
      <g fill="var(--text-muted)" opacity=".45">
        <circle cx="32" cy="54" r="1" />
        <circle cx="109" cy="28" r="1.3" />
        <circle cx="217" cy="79" r="1" />
        <circle cx="61" cy="179" r="1.2" />
        <circle cx="193" cy="184" r="1" />
      </g>
    </svg>
  );
}
