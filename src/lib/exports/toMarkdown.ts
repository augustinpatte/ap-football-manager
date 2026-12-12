import type { ExportCell, ExportDocument, ExportSection } from "./exportTable";

/** Text as a Markdown table cell or line: no line break ends it and no character restyles it. */
function inline(text: string): string {
  return text.replaceAll(/[\r\n]+/g, " ").replaceAll(/[\\`*_[\]<>|#]/g, "\\$&");
}

function cell(value: ExportCell): string {
  if (value === null) return "–";
  return typeof value === "number" ? String(value) : inline(value);
}

function table({ title, columns, rows }: ExportSection): string[] {
  const row = (cells: string[]) => `| ${cells.join(" | ")} |`;
  return [
    ...(title ? [`## ${inline(title)}`, ""] : []),
    row(columns.map(inline)),
    row(columns.map(() => "---")),
    ...rows.map((cells) => row(cells.map(cell))),
    "",
  ];
}

/** The document as readable Markdown; `–` marks a value nobody recorded. */
export function toMarkdown(document: ExportDocument): string {
  return [
    `# ${inline(document.title)}`,
    "",
    ...document.notes.map((note) => `- ${inline(note)}`),
    ...(document.notes.length > 0 ? [""] : []),
    ...document.sections.flatMap(table),
  ].join("\n");
}
