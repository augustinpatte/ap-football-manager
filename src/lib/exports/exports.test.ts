import { describe, expect, it } from "vitest";
import type { ExportDocument } from "./exportTable";
import { exportFileName } from "./fileName";
import { toCsv } from "./toCsv";
import { toMarkdown } from "./toMarkdown";

const BOM = "﻿";

const doc = (rows: ExportDocument["sections"][number]["rows"]): ExportDocument => ({
  title: "Table",
  notes: ["Season 2026, league"],
  sections: [{ columns: ["Name", "Goals"], rows }],
});

const csvRows = (document: ExportDocument) =>
  toCsv(document).slice(BOM.length).split("\r\n").slice(4, -1);

describe("toCsv", () => {
  /** Given commas, quotes, line breaks and edge spaces, then each cell is quoted as CSV requires. */
  it("quotes what CSV requires", () => {
    expect(csvRows(doc([['Smith, "Jr"', 1]]))).toEqual(['"Smith, ""Jr""",1']);
    expect(toCsv(doc([["two\nlines", 1]]))).toContain('"two\nlines",1');
    expect(csvRows(doc([[" padded ", 1]]))).toEqual(['" padded ",1']);
  });

  /** Given names a spreadsheet would run as formulas, then each is kept as text; numbers,
   *  negative ones included, stay numbers. */
  it("neutralizes formula injection without changing numbers", () => {
    const rows = csvRows(
      doc([
        ["=HYPERLINK(1)", -3],
        ["+1", 2],
        ["-2+3", 0],
        ["@SUM(A1)", 1.5],
        ["\tTab", 1],
        ["＝FULLWIDTH", 1],
      ]),
    );
    expect(rows).toEqual([
      "'=HYPERLINK(1),-3",
      "'+1,2",
      "'-2+3,0",
      "'@SUM(A1),1.5",
      "'\tTab,1",
      "'＝FULLWIDTH,1",
    ]);
  });

  /** Given a value nobody recorded, then it is blank, never zero. */
  it("leaves a missing value blank", () => {
    expect(csvRows(doc([["A", null]]))).toEqual(["A,"]);
  });

  /** Given accents and CJK, then they are written as they are behind a byte-order mark. */
  it("keeps every alphabet", () => {
    const csv = toCsv(doc([["Müller 球", 1]]));
    expect(csv.startsWith(BOM)).toBe(true);
    expect(csv).toContain("Müller 球,1");
  });
});

describe("toMarkdown", () => {
  /** Given names carrying Markdown, then they cannot restyle the table or break its row. */
  it("escapes what would restyle a cell", () => {
    const markdown = toMarkdown(doc([["a|b **c** <i>\nd", null]]));
    expect(markdown).toContain("| a\\|b \\*\\*c\\*\\* \\<i\\> d | – |");
    expect(markdown).toContain("# Table");
    expect(markdown).toContain("- Season 2026, league");
  });
});

describe("exportFileName", () => {
  /** Given a title with separators, reserved characters and leading dots, then the name is a plain
   *  file name, and an empty one still has a name. */
  it("is a plain file name", () => {
    expect(exportFileName("../Bayern: players / 2026?", "csv")).toBe("Bayern-players-2026.csv");
    expect(exportFileName("  ", "md")).toBe("export.md");
    expect(exportFileName("球队 – Équipe", "csv")).toBe("球队-–-Équipe.csv");
  });
});
