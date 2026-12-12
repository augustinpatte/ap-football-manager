/** A suggested file name from a title: readable, without path or reserved characters. */
export function exportFileName(title: string, extension: "csv" | "md"): string {
  const stem = title
    .replaceAll(/[/\\:*?"<>|\p{Cc}]+/gu, " ")
    .trim()
    .replaceAll(/\s+/g, "-")
    .replace(/^[.-]+/, "")
    .slice(0, 80);
  return `${stem || "export"}.${extension}`;
}
