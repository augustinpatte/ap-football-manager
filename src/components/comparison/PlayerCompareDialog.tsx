import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { useKeyedQuery } from "../../hooks/useKeyedQuery";
import { type ComparedPlayer, comparePlayers } from "../../services/analysisService";
import type { GameStateData } from "../../store/gameStore";
import { LinkName, StatusNotes, useAnalysisNames } from "../analysis/shared";
import ExportButtons from "../export/ExportButtons";
import { Button, Dialog } from "../ui";
import { comparisonExport } from "./comparisonExport";
import { comparisonNotes } from "./comparisonNotes";
import { type CompareRow, compareRows, standsOut } from "./comparisonRows";
import PlayerPicker from "./PlayerPicker";

export const COMPARE_MAX = 4;

const HEAD = "py-2 px-3 text-left text-caption font-heading font-bold text-fg";
const CELL = "py-1.5 px-3 text-body text-fg align-top";
/** The measure's name stays in view while the players scroll sideways. */
const STUCK = "sticky left-0 bg-panel text-left font-normal text-fg-muted";
const SECTIONS: CompareRow["section"][] = ["profile", "scouting", "season", "attributes", "club"];

/** An extra row a screen adds from what it already holds about the same players. */
export interface ExtraRow {
  label: string;
  text: (playerId: string) => string | null;
}

interface PlayerCompareDialogProps {
  gameState: GameStateData;
  initialPlayerIds: string[];
  extraRows?: ExtraRow[];
  /** Told when the players compared change, so a selection behind the dialog follows. */
  onPlayersChange?: (playerIds: string[]) => void;
  /** Where a player's name leads; the dialog closes first. */
  onSelectPlayer?: (playerId: string) => void;
  onClose: () => void;
}

function Cells({ row, players }: { row: CompareRow; players: ComparedPlayer[] }) {
  const { t } = useTranslation();
  const best = standsOut(row, players);
  return (
    <>
      {players.map((player) => {
        const text = row.text(player);
        return (
          <td key={player.playerId} className={CELL}>
            {text === null ? (
              <span className="text-fg-muted">{t("scouting.dossier.unknown")}</span>
            ) : best === player.playerId ? (
              <strong>
                {row.node?.(player) ?? text}
                <span aria-hidden="true"> ▲</span>
                <span className="sr-only"> ({t("analysis.compare.highest")})</span>
              </strong>
            ) : (
              (row.node?.(player) ?? text)
            )}
          </td>
        );
      })}
    </>
  );
}

function CompareTable({
  players,
  rows,
  extraRows,
  onRemove,
  onOpen,
}: {
  onOpen?: (playerId: string) => void;
  players: ComparedPlayer[];
  rows: CompareRow[];
  extraRows: ExtraRow[];
  onRemove: (playerId: string) => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="overflow-x-auto p-1">
      <table className="w-full">
        <caption className="sr-only">{t("scouting.dossier.compareTitle")}</caption>
        <thead>
          <tr>
            <td className={HEAD}>
              <span className="sr-only">{t("scouting.dossier.compareMeasure")}</span>
            </td>
            {players.map((player) => (
              <th key={player.playerId} scope="col" className={HEAD}>
                <LinkName onClick={onOpen ? () => onOpen(player.playerId) : undefined}>
                  {player.name}
                </LinkName>
              </th>
            ))}
          </tr>
          {/* Its own row, so the button is not read as part of every cell's column heading. */}
          <tr className="border-b border-line">
            <td />
            {players.map((player) => (
              <td key={player.playerId} className="px-3 pb-1">
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => onRemove(player.playerId)}
                  aria-label={t("analysis.compare.remove", { player: player.name })}
                >
                  ×
                </Button>
              </td>
            ))}
          </tr>
        </thead>
        {SECTIONS.map((section) => {
          const of = rows.filter((row) => row.section === section);
          if (of.length === 0) return null;
          return (
            <tbody key={section}>
              <tr>
                <th
                  scope="colgroup"
                  colSpan={players.length + 1}
                  className="px-3 pt-3 text-left text-caption font-heading font-bold uppercase tracking-label text-fg-muted"
                >
                  {t(`analysis.compare.section.${section}`)}
                </th>
              </tr>
              {of.map((row) => (
                <tr key={row.key} className="border-b border-line">
                  <th scope="row" className={`${CELL} ${STUCK}`}>
                    {row.label}
                  </th>
                  <Cells row={row} players={players} />
                </tr>
              ))}
              {section === "scouting" &&
                extraRows.map((row) => (
                  <tr key={row.label} className="border-b border-line">
                    <th scope="row" className={`${CELL} ${STUCK}`}>
                      {row.label}
                    </th>
                    {players.map((player) => (
                      <td key={player.playerId} className={CELL}>
                        {row.text(player.playerId) ?? (
                          <span className="text-fg-muted">{t("scouting.dossier.unknown")}</span>
                        )}
                      </td>
                    ))}
                  </tr>
                ))}
            </tbody>
          );
        })}
      </table>
    </div>
  );
}

/** Two to four players side by side, each as far as the manager's club may read him. */
export default function PlayerCompareDialog({
  gameState,
  initialPlayerIds,
  extraRows = [],
  onPlayersChange,
  onSelectPlayer,
  onClose,
}: PlayerCompareDialogProps) {
  const { t } = useTranslation();
  const titleId = useId();
  const names = useAnalysisNames(gameState);
  const [ids, setIds] = useState(() => initialPlayerIds.slice(0, COMPARE_MAX));
  const search = useRef<HTMLInputElement>(null);
  const change = useRef(onPlayersChange);
  change.current = onPlayersChange;
  useEffect(() => change.current?.(ids), [ids]);
  const { data, status } = useKeyedQuery(
    ids.length === 0 ? null : ids.join("|"),
    gameState.clock.current_date,
    () => comparePlayers(ids),
    "comparison",
  );
  // While the next answer loads, the last one stays, without the players just removed.
  const players = (data ?? []).filter((player) => ids.includes(player.playerId));
  const rows = compareRows(t, names, players);
  const notes = comparisonNotes(players, t);
  const extraForExport: CompareRow[] = extraRows.map((row) => ({
    key: row.label,
    label: row.label,
    section: "scouting",
    text: (p) => row.text(p.playerId),
  }));

  return (
    <Dialog
      labelledBy={titleId}
      onClose={onClose}
      dismissOnBackdrop
      className="max-h-full w-full max-w-5xl overflow-auto rounded-xl p-6"
    >
      <div className="flex flex-col gap-4">
        <h3 id={titleId} className="font-heading text-heading font-bold text-fg">
          {t("scouting.dossier.compareTitle")}
        </h3>
        <PlayerPicker
          gameState={gameState}
          chosen={ids}
          full={ids.length >= COMPARE_MAX}
          inputRef={search}
          onPick={(id) => setIds((held) => (held.length < COMPARE_MAX ? [...held, id] : held))}
        />
        {ids.length === 0 ? (
          <p className="text-body text-fg-muted">{t("analysis.compare.empty")}</p>
        ) : (
          <StatusNotes status={status} />
        )}
        {players.length > 0 && (
          <>
            {players.length === 1 && (
              <p role="note" className="text-caption text-fg-muted">
                {t("analysis.compare.needTwo")}
              </p>
            )}
            {notes.map((note) => (
              <p key={note} role="note" className="text-caption text-fg-muted">
                {note}
              </p>
            ))}
            <CompareTable
              players={players}
              rows={rows}
              extraRows={extraRows}
              onOpen={
                onSelectPlayer
                  ? (id) => {
                      onClose();
                      onSelectPlayer(id);
                    }
                  : undefined
              }
              onRemove={(id) => {
                setIds((held) => held.filter((other) => other !== id));
                // The pressed button goes with its column.
                search.current?.focus();
              }}
            />
            <p className="text-caption text-fg-subtle">{t("analysis.compare.seasonScope")}</p>
            <p className="text-caption text-fg-subtle">{t("scouting.dossier.estimateNote")}</p>
            <ExportButtons
              disabled={status === "loading"}
              build={() =>
                comparisonExport(
                  players,
                  [...rows, ...extraForExport],
                  notes,
                  names.date(gameState.clock.current_date),
                  t,
                )
              }
            />
          </>
        )}
        <div className="flex justify-end">
          <Button size="sm" variant="outline" onClick={onClose}>
            {t("common.close")}
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
