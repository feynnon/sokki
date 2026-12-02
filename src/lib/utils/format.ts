/** Bytes in a megabyte (MiB), as model sizes and download speeds count them. */
export const BYTES_PER_MB = 1024 * 1024;

export const formatModelSize = (sizeMb: number | null | undefined): string => {
  if (!sizeMb || !Number.isFinite(sizeMb) || sizeMb <= 0) {
    return "Unknown size";
  }

  if (sizeMb >= 1024) {
    const sizeGb = sizeMb / 1024;
    const formatter = new Intl.NumberFormat(undefined, {
      minimumFractionDigits: sizeGb >= 10 ? 0 : 1,
      maximumFractionDigits: sizeGb >= 10 ? 0 : 1,
    });
    return `${formatter.format(sizeGb)} GB`;
  }

  const formatter = new Intl.NumberFormat(undefined, {
    minimumFractionDigits: sizeMb >= 100 ? 0 : 1,
    maximumFractionDigits: sizeMb >= 100 ? 0 : 1,
  });

  return `${formatter.format(sizeMb)} MB`;
};

/** When something resets (Unix seconds), in the person's own time format:
 * "18:00" today, "Thu 09:00" within a week, else "5 Dec, 09:00". */
export const formatResetTime = (
  unixSeconds: number,
  locale?: string,
  now: Date = new Date(),
): string => {
  const at = new Date(unixSeconds * 1000);
  const time = at.toLocaleTimeString(locale, {
    hour: "numeric",
    minute: "2-digit",
  });
  if (at.toDateString() === now.toDateString()) return time;
  const days = (at.getTime() - now.getTime()) / 86_400_000;
  const day = at.toLocaleDateString(
    locale,
    days < 6 ? { weekday: "short" } : { day: "numeric", month: "short" },
  );
  return `${day} ${time}`;
};
