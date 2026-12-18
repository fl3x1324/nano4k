export function formatCost(usd: number | null | undefined): string {
  if (usd == null) return "—";
  if (usd === 0) return "$0";
  return usd < 0.1 ? `$${usd.toFixed(3)}` : `$${usd.toFixed(2)}`;
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(v >= 10 ? 0 : 1)} ${units[i]}`;
}

export function formatDuration(ms: number): string {
  const s = Math.round(ms / 1000);
  if (s < 60) return `${s}s`;
  return `${Math.floor(s / 60)}m ${String(s % 60).padStart(2, "0")}s`;
}

export function parseRatio(r: string): number | null {
  const m = /^(\d+(?:\.\d+)?):(\d+(?:\.\d+)?)$/.exec(r.trim());
  if (!m) return null;
  const w = Number(m[1]);
  const h = Number(m[2]);
  return w > 0 && h > 0 ? w / h : null;
}

const SIZE_EDGE: Record<string, number> = {
  "512": 512,
  "1K": 1024,
  "2K": 2048,
  "4K": 4096,
  "8K": 8192,
};

export function sizeLabel(size: string): string {
  return size === "512" ? "0.5K" : size;
}

/** Approximate output pixel dimensions (same area as edge², rounded to 16 px). */
export function approxDims(size: string | null, ratio: string | null): [number, number] | null {
  const edge = SIZE_EDGE[size ?? "1K"];
  if (!edge) return null;
  const r = ratio ? parseRatio(ratio) : 1;
  if (!r) return null;
  const area = edge * edge;
  const round = (v: number) => Math.round(v / 16) * 16;
  return [round(Math.sqrt(area * r)), round(Math.sqrt(area / r))];
}

export function formatDims(d: [number, number] | null): string {
  return d ? `${d[0]} × ${d[1]}` : "";
}

export function megapixels(w: number, h: number): string {
  return `${((w * h) / 1e6).toFixed(1)} MP`;
}

export function relativeTime(iso: string, now = Date.now()): string {
  const t = Date.parse(iso);
  if (Number.isNaN(t)) return "";
  const s = Math.max(0, Math.round((now - t) / 1000));
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)}m ago`;
  if (s < 86400) return `${Math.floor(s / 3600)}h ago`;
  return new Date(t).toLocaleDateString();
}

export function basename(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}
