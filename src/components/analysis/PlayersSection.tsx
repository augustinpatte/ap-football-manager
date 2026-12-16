import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { useKeyedQuery } from "../../hooks/useKeyedQuery";
import {
  getPlayerStatistics,
  type PlayerRow,
  type PlayerSortKey,
  type PlayerStatistics,
  type PlayerStatsQuery,
  type Population,
  type PositionGroup,
} from "../../services/analysisService";
import type { CompetitionScope } from "../../services/teamAnalysisService";
import type { GameStateData } from "../../store/gameStore";
import PlayerCompareDialog, { COMPARE_MAX } from "../comparison/PlayerCompareDialog";
import ExportButtons from "../export/ExportButtons";
import { Button, Card, CardBody, CardHeader } from "../ui";
import { playersExport } from "./playersExport";
import { positionGroupKey } from "./positionKeys";
import { ratingRun } from "./analysis.helpers";
import PlayersTable from "./PlayersTable";
import { type AnalysisNames, Filter, FOCUS, LinkName, StatusNotes } from "./shared";

const PAGE = 25;
const SCOPES: CompetitionScope[] = ["competitive", "league", "cup", "continental"];
const POSITIONS: PositionGroup[] = ["goalkeeper", "defender", "midfielder", "forward"];
const MINUTES = [0, 270, 450, 900];
const POPULATIONS: Population[] = ["team", "competition"];

type Choices = Omit<PlayerStatsQuery, "teamId" | "limit">;

const START: Choices = {
  population: "team",
  competition: "league",
  minMinutes: 0,
  search: "",
  sort: "contributions",
  ascending: false,
  offset: 0,
};

function Filters({
  choices,
  change,
  statistics,
  names,
  competitions,
}: {
  choices: Choices;
  change: (patch: Partial<Choices>) => void;
  statistics: PlayerStatistics | null;
  names: AnalysisNames;
  competitions: string[];
}) {
  const { t } = useTranslation();
  const searchId = useId();
  return (
    <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
      <Filter
        label={t("analysis.players.population.label")}
        value={choices.population}
        onChange={(value) => change({ population: value as Population })}
      >
        {POPULATIONS.map((value) => (
          <option key={value} value={value}>
            {t(`analysis.players.population.${value}`)}
          </option>
        ))}
      </Filter>
      <Filter
        label={t("analysis.competition.label")}
        value={choices.competitionId ? `id:${choices.competitionId}` : choices.competition}
        onChange={(value) =>
          change(
            value.startsWith("id:")
              ? { competitionId: value.slice(3) }
              : { competition: value as CompetitionScope, competitionId: undefined },
          )
        }
      >
        {SCOPES.map((value) => (
          <option key={value} value={value}>
            {t(`analysis.competition.${value}`)}
          </option>
        ))}
        {competitions.map((id) => (
          <option key={id} value={`id:${id}`}>
            {names.competition(id)}
          </option>
        ))}
      </Filter>
      <Filter
        label={t("analysis.players.column.position")}
        value={choices.position ?? ""}
        onChange={(value) => change({ position: (value || undefined) as PositionGroup })}
      >
        <option value="">{t("analysis.players.allPositions")}</option>
        {POSITIONS.map((value) => (
          <option key={value} value={value}>
            {t(positionGroupKey(value))}
          </option>
        ))}
      </Filter>
      <Filter
        label={t("analysis.players.minMinutes")}
        value={String(choices.minMinutes)}
        onChange={(value) => change({ minMinutes: Number(value) })}
      >
        {MINUTES.map((value) => (
          <option key={value} value={String(value)}>
            {String(value)}
          </option>
        ))}
      </Filter>
      {statistics && statistics.seasonsAvailable.length > 1 && (
        <Filter
          label={t("analysis.season.label")}
          value={String(choices.season ?? statistics.season)}
          onChange={(value) => change({ season: Number(value), competitionId: undefined })}
        >
          {statistics.seasonsAvailable.map((value) => (
            <option key={value} value={String(value)}>
              {String(value)}
            </option>
          ))}
        </Filter>
      )}
      <div className="flex items-center gap-2">
        <label htmlFor={searchId} className="text-body text-fg-muted">
          {t("analysis.players.search")}
        </label>
        <input
          id={searchId}
          type="search"
          value={choices.search}
          onChange={(e) => change({ search: e.target.value })}
          className={`w-40 rounded-md border border-line bg-panel px-2 py-1 text-body text-fg ${FOCUS}`}
        />
      </div>
    </div>
  );
}

/** The three with the most goals and assists of the selection. */
function TopContributors({
  query,
  date,
  onSelectPlayer,
}: {
  query: PlayerStatsQuery;
  date: string;
  onSelectPlayer?: (playerId: string) => void;
}) {
  const { t } = useTranslation();
  const top: PlayerStatsQuery = {
    ...query,
    position: undefined,
    minMinutes: 0,
    search: "",
    sort: "contributions",
    ascending: false,
    offset: 0,
    limit: 3,
  };
  const { data } = useKeyedQuery(
    `top|${JSON.stringify(top)}`,
    date,
    () => getPlayerStatistics(top),
    `top|${query.teamId}`,
  );
  const rows = (data?.rows ?? []).filter((row) => row.goals + row.assists > 0);
  if (rows.length === 0) return null;
  return (
    <Card>
      <CardHeader>{t("analysis.players.top")}</CardHeader>
      <CardBody>
        <ol className="space-y-1 text-body text-fg">
          {rows.map((row) => (
            <li key={row.playerId}>
              <LinkName
                onClick={
                  onSelectPlayer && row.name ? () => onSelectPlayer(row.playerId) : undefined
                }
              >
                {row.name || t("common.unknown")}
              </LinkName>{" "}
              <span className="text-fg-muted">
                {t("analysis.players.topLine", {
                  goals: row.goals,
                  assists: row.assists,
                  appearances: row.appearances,
                })}
              </span>
              {row.recentRatings.length > 0 && (
                <span className="text-fg-muted">
                  {" · "}
                  {t("analysis.players.recentRatings")}: {ratingRun(row.recentRatings)}
                </span>
              )}
            </li>
          ))}
        </ol>
      </CardBody>
    </Card>
  );
}

/** Every row passing the filters, page by page, for an export of the whole selection. */
async function allRows(query: PlayerStatsQuery): Promise<PlayerRow[]> {
  const rows: PlayerRow[] = [];
  for (;;) {
    const page = await getPlayerStatistics({ ...query, offset: rows.length, limit: 100 });
    if (!page || page.rows.length === 0) return rows;
    rows.push(...page.rows);
    if (rows.length >= page.total) return rows;
  }
}

function Pages({
  offset,
  shown,
  total,
  settled,
  onMove,
}: {
  offset: number;
  shown: number;
  total: number;
  /** Whether the rows are those of `offset`; while the next page loads, they are not. */
  settled: boolean;
  onMove: (offset: number) => void;
}) {
  const { t } = useTranslation();
  const range = useRef("");
  if (settled) {
    range.current = t("analysis.players.range", {
      from: total === 0 ? 0 : offset + 1,
      to: offset + shown,
      total,
    });
  }
  return (
    <div className="flex items-center gap-2">
      {/* `aria-disabled`, so the button pressed to reach an end keeps the focus there. */}
      <Button
        size="sm"
        variant="outline"
        aria-disabled={offset === 0}
        onClick={() => offset > 0 && onMove(Math.max(0, offset - PAGE))}
      >
        {t("analysis.players.previous")}
      </Button>
      <p role="status" className="text-caption text-fg-muted">
        {range.current}
      </p>
      <Button
        size="sm"
        variant="outline"
        aria-disabled={offset + shown >= total}
        onClick={() => offset + shown < total && onMove(offset + PAGE)}
      >
        {t("analysis.players.next")}
      </Button>
    </div>
  );
}

/** What players did in the recorded matches, by club or by competition. */
export default function PlayersSection({
  gameState,
  teamId,
  names,
  onSelectPlayer,
}: {
  gameState: GameStateData;
  teamId: string;
  names: AnalysisNames;
  onSelectPlayer?: (playerId: string) => void;
}) {
  const { t } = useTranslation();
  const [choices, setChoices] = useState<Choices>(START);
  const [compared, setCompared] = useState<string[]>([]);
  const [comparing, setComparing] = useState(false);
  // Any change but a page turn starts again at the first page.
  const change = (patch: Partial<Choices>) =>
    setChoices((held) => ({ ...held, offset: 0, ...patch }));
  const query: PlayerStatsQuery = { ...choices, teamId, limit: PAGE };
  const date = gameState.clock.current_date;
  const { data, status } = useKeyedQuery(
    JSON.stringify(query),
    date,
    () => getPlayerStatistics(query),
    teamId,
  );
  const competitions = (gameState.competitions ?? [])
    .filter((c) => c.participant_ids?.includes(teamId))
    .map((c) => c.id);
  const sortBy = (key: PlayerSortKey) =>
    change(
      key === choices.sort ? { ascending: !choices.ascending } : { sort: key, ascending: false },
    );
  const scope = choices.competitionId
    ? names.competition(choices.competitionId)
    : t(`analysis.competition.${choices.competition}`);
  const title =
    choices.population === "team"
      ? `${names.club(teamId)} – ${t("analysis.players.title")}`
      : `${scope} – ${t("analysis.players.title")}`;

  return (
    <div className="flex flex-col gap-4">
      <Filters
        choices={choices}
        change={change}
        statistics={data}
        names={names}
        competitions={competitions}
      />
      {(!data || status === "failed") && <StatusNotes status={status} />}
      {status === "ready" && !data && (
        <p className="text-body text-fg-muted">{t("analysis.empty")}</p>
      )}
      {data && (
        <div className="flex flex-col gap-4" aria-busy={status === "loading"}>
          <TopContributors query={query} date={date} onSelectPlayer={onSelectPlayer} />
          <div className="flex flex-wrap items-center justify-between gap-2">
            <ExportButtons
              disabled={status === "loading"}
              build={async () =>
                playersExport(
                  data,
                  await allRows(query),
                  {
                    title: `${title} ${data.season}`,
                    filters: [
                      `${t("analysis.season.label")}: ${data.season}`,
                      scope,
                      choices.position
                        ? t(positionGroupKey(choices.position))
                        : t("analysis.players.allPositions"),
                      `${t("analysis.players.minMinutes")}: ${choices.minMinutes}`,
                      choices.search ? `${t("analysis.players.search")}: ${choices.search}` : "",
                    ]
                      .filter(Boolean)
                      .join(" · "),
                  },
                  names,
                  date,
                  t,
                )
              }
            />
            <Button
              size="sm"
              variant="outline"
              aria-disabled={compared.length < 2}
              onClick={() => compared.length >= 2 && setComparing(true)}
            >
              {t("scouting.dossier.compare", { count: compared.length })}
            </Button>
          </div>
          {compared.length >= COMPARE_MAX && (
            <p role="note" className="text-caption text-fg-muted">
              {t("analysis.compare.full")}
            </p>
          )}
          {data.rows.length === 0 ? (
            <p className="text-body text-fg-muted">{t("analysis.players.none")}</p>
          ) : (
            <PlayersTable
              rows={data.rows}
              names={names}
              sort={choices.sort}
              ascending={choices.ascending}
              onSort={sortBy}
              compared={compared}
              compareFull={compared.length >= COMPARE_MAX}
              onToggleCompared={(id) =>
                setCompared((held) =>
                  held.includes(id) ? held.filter((other) => other !== id) : [...held, id],
                )
              }
              onSelectPlayer={onSelectPlayer}
            />
          )}
          <Pages
            offset={choices.offset}
            shown={data.rows.length}
            total={data.total}
            settled={status !== "loading"}
            onMove={(offset) => setChoices((held) => ({ ...held, offset }))}
          />
          <div className="flex flex-col gap-1 text-caption text-fg-muted">
            <p>
              {t("analysis.players.coverage", {
                measured: data.measuredMatches,
                matches: data.matches,
              })}
            </p>
            <p>{t("analysis.players.per90Note", { minutes: data.per90MinMinutes })}</p>
            <p>{t("analysis.passNote")}</p>
            <p>
              {data.cohort
                ? t("analysis.players.cohort", {
                    competition: names.competition(data.cohort.competitionId),
                    minutes: data.percentileMinMinutes,
                  })
                : t(`analysis.standing.no.${data.noCohort ?? "tooFewMatches"}`, { min: 5 })}
            </p>
          </div>
        </div>
      )}
      {comparing && (
        <PlayerCompareDialog
          gameState={gameState}
          initialPlayerIds={compared}
          onPlayersChange={setCompared}
          onSelectPlayer={onSelectPlayer}
          onClose={() => setComparing(false)}
        />
      )}
    </div>
  );
}
