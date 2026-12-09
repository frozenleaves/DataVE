export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function filePathName(path: string): string {
  const normalized = path.replace(/\\/g, "/");
  return normalized.slice(normalized.lastIndexOf("/") + 1) || path;
}

export function lineCountLabel(
  totalLines: number | null,
  indexedLines: number,
  indexComplete: boolean,
): string {
  if (indexComplete && totalLines !== null) {
    return `${totalLines.toLocaleString()} 行`;
  }
  return `${indexedLines.toLocaleString()} 行…`;
}
