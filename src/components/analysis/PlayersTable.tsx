import { Fragment, useState } from "react";
import { useTranslation } from "react-i18next";

import type { PlayerRow, PlayerSortKey } from "../../services/analysisService";
import { Button, Checkbox, NotRecorded } from "../ui";
import { figure, passSplitLines, ratingRun } from "./analysis.helpers";
import { PLAYER_COLUMNS } from "./playerColumns";
import { positionShortKey } from "./positionKeys";
import { type AnalysisNames, DataTable, FOCUS, LinkName, ROW_HEAD, TD, TH } from "./shared";

/** What stands behind a row: his percentiles among his position, and his recent ratings. */
function Detail({ row }: { row: PlayerRow }) {
  const { t } = useTranslation();
  return (
    <div className="flex flex-col gap-1 py-1 text-caption text-fg">
      <p>
        <span className="text-fg-muted">{t("analysis.players.recentRatings")}: </span>
        {row.recentRatings.length > 0
          ? ratingRun(row.recentRatings)
          : t("analysis.players.noRatings")}
      </p>
      {row.passSplit.length > 0 && (
        <div>
          <span className="text-fg-muted">{t("analysis.players.column.passSplit")}: </span>
          {row.passSplit.length > 1 && (
            <span className="text-fg-muted">{t("analysis.players.passMixed")} </span>
          )}
          <ul className="list-disc pl-5">
            {passSplitLines(t, row.passSplit).map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </div>
      )}
      {row.percentiles.length === 0 ? (
        <p className="text-fg-muted">{t("analysis.players.noPercentiles")}</p>
      ) : (
        <ul className="flex flex-wrap gap-x-4 gap-y-1">
          {row.percentiles.map((p) => (
            <li key={p.metric}>
              {t("analysis.players.percentile", {
                metric: t(`analysis.players.column.${p.metric}`),
                value: figure(p.value),
                percentile: p.percentile,
                peers: p.peers,
              })}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

interface TableProps {
  rows: PlayerRow[];
  names: AnalysisNames;
  sort: PlayerSortKey;
  ascending: boolean;
  onSort: (key: PlayerSortKey) => void;
  compared: string[];
  onToggleCompared: (playerId: string) => void;
  compareFull: boolean;
  onSelectPlayer?: (playerId: string) => void;
}

function SortHeader({
  label,
  sortKey,
  props,
  className = "",
}: {
  label: string;
  sortKey?: PlayerSortKey;
  props: TableProps;
  className?: string;
}) {
  const active = sortKey === props.sort;
  // Numbers read largest first and names A to Z unless turned: for a name that is ascending.
  const ascending = sortKey === "name" ? !props.ascending : props.ascending;
  return (
    <th
      scope="col"
      aria-sort={active ? (ascending ? "ascending" : "descending") : undefined}
      className={`${TH} ${className}`}
    >
      {sortKey ? (
        <button
          type="button"
          onClick={() => props.onSort(sortKey)}
          className={`rounded-sm text-left font-bold hover:underline ${FOCUS}`}
        >
          {label}
          <span aria-hidden="true">{active ? (ascending ? " ▲" : " ▼") : ""}</span>
        </button>
      ) : (
        label
      )}
    </th>
  );
}

function Row({ row, props }: { row: PlayerRow; props: TableProps }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const name = row.name || t("common.unknown");
  const select = props.onSelectPlayer;
  const chosen = props.compared.includes(row.playerId);
  return (
    <Fragment>
      <tr>
        <td className="py-1 pr-2">
          <Checkbox
            aria-label={t("scouting.dossier.selectToCompare", { player: name })}
            checked={chosen}
            disabled={!chosen && props.compareFull}
            onChange={() => props.onToggleCompared(row.playerId)}
          />
        </td>
        <th scope="row" className={`${ROW_HEAD} sticky left-0 whitespace-nowrap bg-panel`}>
          <LinkName onClick={select && row.name ? () => select(row.playerId) : undefined}>
            <span className="text-fg">{name}</span>
          </LinkName>
          {row.retired && (
            <span className="ml-1 text-fg-muted">({t("analysis.compare.retired")})</span>
          )}
        </th>
        {/* Outside the row header, so it is not read as part of the player's name in every cell. */}
        <td className="py-1 pr-2">
          <Button
            size="sm"
            variant="ghost"
            aria-expanded={open}
            aria-label={t("analysis.players.details", { player: name })}
            onClick={() => setOpen((held) => !held)}
          >
            <span aria-hidden="true">{open ? "−" : "+"}</span>
          </Button>
        </td>
        <td className={TD}>{row.position ? t(positionShortKey(row.position)) : <NotRecorded />}</td>
        <td className={`${TD} whitespace-nowrap`}>
          {row.teamIds.map(props.names.club).join(" / ")}
        </td>
        {PLAYER_COLUMNS.map((column) => {
          const value = column.value(row);
          return (
            <td key={column.key} className={TD}>
              {value === null ? <NotRecorded /> : figure(value)}
            </td>
          );
        })}
      </tr>
      {open && (
        <tr>
          <td colSpan={PLAYER_COLUMNS.length + 5} className="bg-sunken px-3">
            {/* Held at the left edge and bounded, so it is read without scrolling the table. */}
            <div className="sticky left-0 max-w-2xl">
              <Detail row={row} />
            </div>
          </td>
        </tr>
      )}
    </Fragment>
  );
}

export default function PlayersTable(props: TableProps) {
  const { t } = useTranslation();
  return (
    <DataTable caption={t("analysis.players.title")} className="scroll-pl-44">
      <thead>
        <tr className="border-b border-line text-fg-muted">
          <th scope="col" className={TH}>
            <span className="sr-only">{t("analysis.compare.title")}</span>
          </th>
          <SortHeader
            label={t("analysis.players.column.name")}
            sortKey="name"
            props={props}
            className="sticky left-0 bg-panel"
          />
          <th scope="col" className={TH}>
            <span className="sr-only">{t("analysis.players.percentilesColumn")}</span>
          </th>
          <th scope="col" className={TH}>
            {t("analysis.players.column.position")}
          </th>
          <th scope="col" className={TH}>
            {t("analysis.players.column.clubs")}
          </th>
          {PLAYER_COLUMNS.map((column) => (
            <SortHeader
              key={column.key}
              label={t(`analysis.players.column.${column.key}`)}
              sortKey={column.sort}
              props={props}
            />
          ))}
        </tr>
      </thead>
      <tbody className="divide-y divide-line">
        {props.rows.map((row) => (
          <Row key={row.playerId} row={row} props={props} />
        ))}
      </tbody>
    </DataTable>
  );
}
