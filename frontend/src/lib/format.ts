/** "12s ago", "14m ago", "3d ago". Accepts unix seconds or an ISO timestamp. */
export function timeAgo(value: number | string | null | undefined, now: number = Date.now()): string {
  if (value === null || value === undefined || value === "") return "never";
  const ms = typeof value === "number" ? value * 1000 : Date.parse(value);
  if (Number.isNaN(ms) || ms <= 0 || new Date(ms).getUTCFullYear() < 2000) return "never";
  const s = Math.max(0, Math.floor((now - ms) / 1000));
  if (s < 60) return `${s}s ago`;
  if (s < 3600) return `${Math.floor(s / 60)}m ago`;
  if (s < 86400) return `${Math.floor(s / 3600)}h ago`;
  return `${Math.floor(s / 86400)}d ago`;
}

/** "2025-06-14 14:02:11" in UTC. */
export function timestamp(unixSeconds: number): string {
  const d = new Date(unixSeconds * 1000);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getUTCFullYear()}-${p(d.getUTCMonth() + 1)}-${p(d.getUTCDate())} ${p(d.getUTCHours())}:${p(d.getUTCMinutes())}:${p(d.getUTCSeconds())}`;
}

/** "14:02:11" in UTC. */
export function clock(unixSeconds: number): string {
  return timestamp(unixSeconds).slice(11);
}

export function buildPolyline(
  series: { ts: number; online: number }[],
  width: number,
  height: number,
  now: number = Math.floor(Date.now() / 1000),
): string {
  if (series.length === 0) return "";
  const start = now - 24 * 3600;
  const max = Math.max(1, ...series.map((p) => p.online));
  return series
    .map((p) => {
      const x = Math.min(width, Math.max(0, ((p.ts - start) / (24 * 3600)) * width));
      const y = height - 8 - (p.online / max) * (height - 16);
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
}

/** "6d left", "5h left", or "expired" for a unix-seconds deadline. */
export function timeLeft(deadline: number | null, now: number = Date.now()): string {
  if (deadline === null) return "";
  const s = deadline - Math.floor(now / 1000);
  if (s <= 0) return "expired";
  if (s < 3600) return `${Math.max(1, Math.floor(s / 60))}m left`;
  if (s < 86400) return `${Math.floor(s / 3600)}h left`;
  return `${Math.floor(s / 86400)}d left`;
}
