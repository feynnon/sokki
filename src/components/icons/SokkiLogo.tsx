import React, { useId } from "react";

/** The Sokki mark: a sound wave stepping down into a V. */
export const SokkiMark: React.FC<{ size?: number; className?: string }> = ({
  size = 22,
  className,
}) => {
  const bars: [number, number, number][] = [
    [5, 10, 22],
    [13, 16, 22],
    [21, 22, 22],
    [29.5, 28, 26],
    [38, 22, 22],
    [46, 16, 22],
    [54, 10, 22],
  ];
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      className={className}
      aria-hidden="true"
    >
      {bars.map(([x, y, h], i) => (
        <rect
          key={x}
          x={x}
          y={y}
          width={5}
          height={h}
          rx={2.5}
          fill={
            i === 3 ? `var(--color-logo-primary, ${LOGO_MIDDLE})` : "currentColor"
          }
        />
      ))}
    </svg>
  );
};

/** The logo's own colours. The app icon and the website use exactly these;
 * every other logo is SokkiMark, whose bars follow the theme. Robin
 * (2026-12-07): "Please make sure we have the main logo everywhere, no other
 * version of the logo." scripts/check-logo.sh fails on any other variant. */
export const LOGO_BAR = "#ecedef";
export const LOGO_MIDDLE = "#8ab4ff";

/** The app icon (website/favicon.svg): the mark on a dark tile. Use it where
 * Sokki shows itself like a notification (meeting banner, onboarding demo).
 * Its colours never follow the theme. */
export const SokkiAppIcon: React.FC<{ size?: number; className?: string }> = ({
  size = 28,
  className,
}) => {
  const id = useId();
  const bars: [number, number, number][] = [
    [45, 57, 52.8],
    [64.2, 71.4, 52.8],
    [83.4, 85.8, 52.8],
    [103.8, 100.2, 62.4],
    [124.2, 85.8, 52.8],
    [143.4, 71.4, 52.8],
    [162.6, 57, 52.8],
  ];
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 220 220"
      className={className}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#2a2c32" />
          <stop offset="1" stopColor="#141518" />
        </linearGradient>
      </defs>
      <rect width="220" height="220" rx="50" fill={`url(#${id})`} />
      {bars.map(([x, y, h], i) => (
        <rect
          key={x}
          x={x}
          y={y}
          width={12}
          height={h}
          rx={6}
          fill={i === 3 ? LOGO_MIDDLE : LOGO_BAR}
        />
      ))}
    </svg>
  );
};

/** Mark and name: small for the sidebar, large for the welcome screen. */
export const SokkiLogo: React.FC<{ className?: string; large?: boolean }> = ({
  className,
  large = false,
}) => (
  <div
    className={`flex items-center text-text ${large ? "gap-[10px]" : "gap-2"} ${className ?? ""}`}
    aria-label="Sokki"
    role="img"
  >
    <SokkiMark size={large ? 44 : 22} />
    <span
      className={`font-bold tracking-[-0.02em] ${large ? "text-[28px]" : "text-[19px]"}`}
    >
      {"Sokki"}
    </span>
  </div>
);
