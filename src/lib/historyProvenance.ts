import type { RecordOrigin } from "../store/types";

interface Provenanced {
  origin?: RecordOrigin;
}

/**
 * Whether a record of the past may be shown as something that happened: played in the career, or
 * the past of a fictional world. A record the generator made up for a real club or person, one
 * whose origin could not be established, and one that arrives with no origin at all are not.
 * Mirrors `RecordOrigin::presents_as_fact` in the domain crate, which owns the rule.
 */
export function isFactualRecord(record: Provenanced): boolean {
  return record.origin === "Recorded" || record.origin === "Generated";
}

export function factualRecords<T extends Provenanced>(records: readonly T[]): T[] {
  return records.filter(isFactualRecord);
}
