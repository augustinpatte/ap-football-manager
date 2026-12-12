/** A cell of an export: `null` is a value nobody recorded, written as blank and never as zero. */
export type ExportCell = string | number | null;

export interface ExportSection {
  /** A heading for the section; a lone section may have none. */
  title?: string;
  columns: string[];
  rows: ExportCell[][];
}

/**
 * What one export holds: the same values the screen shows, with the scope, filters, units, sample
 * sizes and missing-value rules they need to be read away from it.
 */
export interface ExportDocument {
  title: string;
  /** Lines of context: date, season and competition, filters, coverage and estimate notes. */
  notes: string[];
  sections: ExportSection[];
}
