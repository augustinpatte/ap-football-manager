import type { ExportCell, ExportDocument } from "./exportTable";

/** A text a spreadsheet would run as a formula begins with one of these. */
const FORMULA_START = /^[=+\-@\t\r＝＋－＠]/u;

/**
 * One cell as CSV. A number is written as it is (a negative one stays a number). A text that a
 * spreadsheet would read as a formula is preceded by an apostrophe, so a player or club named
 * `=cmd()` stays a name.
 */
function csvCell(value: ExportCell): string {
  if (value === null) return "";
  if (typeof value === "number") return Number.isFinite(value) ? String(value) : "";
  const text = FORMULA_START.test(value) ? `'${value}` : value;
  return /[",\r\n]|^\s|\s$/.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
}

const csvRow = (cells: ExportCell[]) => cells.map(csvCell).join(",");

/**
 * The document as CSV: title and notes as one-cell rows, then each section's header and rows. It
 * begins with a byte-order mark so spreadsheets read accents and CJK as UTF-8.
 */
export function toCsv(document: ExportDocument): string {
  const lines = [csvRow([document.title]), ...document.notes.map((note) => csvRow([note]))];
  for (const section of document.sections) {
    lines.push("");
    if (section.title) lines.push(csvRow([section.title]));
    lines.push(csvRow(section.columns));
    lines.push(...section.rows.map(csvRow));
  }
  return `﻿${lines.join("\r\n")}\r\n`;
}
