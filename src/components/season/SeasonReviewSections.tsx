import { milestoneSentence } from "../../lib/milestoneSentence";
import type {
  CompetitionResult,
  MoveLine,
  PlayerLine,
  SeasonFinances,
  SeasonReview,
  Transfers,
} from "../../services/seasonReviewService";

export type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

/** What a section needs to word and format the review's facts; none of it computes a figure. */
export interface ReviewContext {
  review: SeasonReview;
  clubName: (clubId: string) => string;
  competitionName: (competitionId: string, fallback: string) => string;
  roundName: (name: string) => string;
  formatDate: (date: string) => string;
  formatMoney: (amount: number) => string;
  t: TranslateFn;
}

const LISTED_MOVES = 5;

export function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="border-t border-line pt-3">
      <h4 className="mb-1 text-caption font-heading font-bold uppercase tracking-label text-fg-muted">
        {title}
      </h4>
      {children}
    </section>
  );
}

function Line({ children }: { children: React.ReactNode }) {
  return <li className="text-body text-fg">{children}</li>;
}

export function competitionLine(
  ctx: ReviewContext,
  competition: CompetitionResult,
  name: string,
): string {
  const { t, roundName } = ctx;
  if (competition.won) return t("seasonReview.competitionWon", { competition: name });
  const champion = competition.championName;
  if (competition.runnerUp) {
    return t("seasonReview.competitionRunnerUp", { competition: name, champion });
  }
  if (competition.furthestRoundName) {
    return t("seasonReview.competitionReached", {
      competition: name,
      round: roundName(competition.furthestRoundName),
      champion,
    });
  }
  return t("seasonReview.competitionLost", { competition: name, champion });
}

export function CompetitionsSection({ ctx }: { ctx: ReviewContext }) {
  const { review, competitionName, t } = ctx;
  if (review.competitions.length === 0) return null;
  return (
    <Section title={t("seasonReview.competitions")}>
      <ul className="space-y-1">
        {review.competitions.map((competition) => (
          <Line key={competition.competitionId}>
            {competitionLine(
              ctx,
              competition,
              competitionName(competition.competitionId, competition.name),
            )}
          </Line>
        ))}
      </ul>
    </Section>
  );
}

export const PEOPLE_KEYS: ReadonlyArray<{
  field: "topScorer" | "assistLeader" | "bestRated" | "academyBreakthrough" | "mostImproved";
  key: string;
}> = [
  { field: "topScorer", key: "seasonReview.topScorer" },
  { field: "assistLeader", key: "seasonReview.assistLeader" },
  { field: "bestRated", key: "seasonReview.bestRated" },
  { field: "academyBreakthrough", key: "seasonReview.breakthrough" },
  { field: "mostImproved", key: "seasonReview.mostImproved" },
];

export function personLine(field: string, line: PlayerLine, t: TranslateFn, key: string): string {
  return t(key, {
    name: line.name,
    value: field === "bestRated" ? line.value.toFixed(2) : Math.round(line.value),
    apps: line.appearances,
  });
}

/** What the leader lines count, said once under them: the club's own matches, or the old counters. */
function LeaderScopeNote({ ctx }: { ctx: ReviewContext }) {
  const { review, formatDate, t } = ctx;
  if (review.leaderScope === "seasonCounters") {
    return <p className="mt-1 text-caption text-fg-muted">{t("seasonReview.leadersLegacy")}</p>;
  }
  if (review.leaderMatches === 0 || !review.leaderFrom) return null;
  return (
    <p className="mt-1 text-caption text-fg-muted">
      {t("seasonReview.leadersScope", {
        matches: review.leaderMatches,
        date: formatDate(review.leaderFrom),
      })}
    </p>
  );
}

export function PeopleSection({ ctx }: { ctx: ReviewContext }) {
  const { review, clubName, formatDate, t } = ctx;
  const shown = PEOPLE_KEYS.flatMap(({ field, key }) => {
    const line = review[field];
    return line ? [{ field, key, line }] : [];
  });
  const win = review.largestWin;
  if (shown.length === 0 && !win) return null;
  return (
    <Section title={t("seasonReview.people")}>
      <ul className="space-y-1">
        {shown.map(({ field, key, line }) => (
          <Line key={field}>{personLine(field, line, t, key)}</Line>
        ))}
        {win && (
          <Line>
            {t("seasonReview.largestWin", {
              score: `${win.goalsFor}–${win.goalsAgainst}`,
              opponent: clubName(win.opponentId),
              date: formatDate(win.date),
            })}
          </Line>
        )}
      </ul>
      <LeaderScopeNote ctx={ctx} />
    </Section>
  );
}

export function MilestonesSection({ ctx }: { ctx: ReviewContext }) {
  const { review, clubName, competitionName, formatDate, t } = ctx;
  if (review.milestones.length === 0) return null;
  return (
    <Section title={t("seasonReview.milestones")}>
      <ul className="space-y-1">
        {review.milestones.map((line) => (
          <Line key={line.key}>
            <span className="font-semibold">{line.subjectName}</span>{" "}
            {milestoneSentence(
              line,
              {
                club: clubName(line.subjectId) || review.clubName,
                competition: competitionName(line.competitionId, ""),
              },
              t,
            )}{" "}
            <span className="text-caption text-fg-muted">{formatDate(line.date)}</span>
          </Line>
        ))}
      </ul>
    </Section>
  );
}

export function moveLine(ctx: ReviewContext, move: MoveLine, lineKey: string): string {
  const { clubName, formatMoney, t } = ctx;
  const parts = [t(lineKey, { name: move.name, club: clubName(move.otherClubId) })];
  if (move.loan) parts.push(t("seasonReview.onLoan"));
  if (move.conversion) parts.push(t("seasonReview.boughtAfterLoan"));
  if (move.retired) parts.push(t("seasonReview.sinceRetired"));
  // A missing fee says nothing; it is never shown as free.
  if (move.fee !== null && !move.loan) parts.push(formatMoney(move.fee));
  return parts.join(" · ");
}

function MoveList({
  ctx,
  title,
  moves,
  lineKey,
}: {
  ctx: ReviewContext;
  title: string;
  moves: MoveLine[];
  lineKey: string;
}) {
  return (
    <div className="mb-1">
      <p className="text-body font-semibold text-fg">{title}</p>
      <ul className="space-y-0.5">
        {moves.slice(0, LISTED_MOVES).map((move) => (
          <Line
            key={`${move.playerId}-${move.date}-${move.conversion ? "c" : move.loan ? "l" : "m"}`}
          >
            {moveLine(ctx, move, lineKey)}
          </Line>
        ))}
      </ul>
      {moves.length > LISTED_MOVES && (
        <p className="text-caption text-fg-muted">
          {ctx.t("seasonReview.moreMoves", { count: moves.length - LISTED_MOVES })}
        </p>
      )}
    </div>
  );
}

function TransferTotals({ ctx, transfers }: { ctx: ReviewContext; transfers: Transfers }) {
  const { formatMoney, t } = ctx;
  return (
    <>
      <p className="text-body text-fg">
        {t(transfers.netFeesReceived >= 0 ? "seasonReview.netReceived" : "seasonReview.netPaid", {
          amount: formatMoney(Math.abs(transfers.netFeesReceived)),
        })}
      </p>
      {transfers.netLoanFeesReceived !== 0 && (
        <p className="text-body text-fg">
          {t(
            transfers.netLoanFeesReceived >= 0
              ? "seasonReview.loanFeesReceived"
              : "seasonReview.loanFeesPaid",
            { amount: formatMoney(Math.abs(transfers.netLoanFeesReceived)) },
          )}
        </p>
      )}
      {transfers.permanentMovesWithoutFee > 0 && (
        <p className="text-caption text-fg-muted">
          {t("seasonReview.feesMissing", { count: transfers.permanentMovesWithoutFee })}
        </p>
      )}
      <p className="text-caption text-fg-muted">{t("seasonReview.transfersNote")}</p>
    </>
  );
}

export function TransfersSection({ ctx }: { ctx: ReviewContext }) {
  const { review, t } = ctx;
  const transfers = review.transfers;
  if (!transfers) return null;
  // An old review keeps the counts and totals but not the lists, and says so (see CompactedNote).
  const listed = transfers.arrivals.length + transfers.departures.length > 0;
  return (
    <Section title={t("seasonReview.transfers")}>
      {listed ? (
        <>
          <MoveList
            ctx={ctx}
            title={t("seasonReview.arrivals", { count: transfers.arrivals.length })}
            moves={transfers.arrivals}
            lineKey="seasonReview.arrivalLine"
          />
          <MoveList
            ctx={ctx}
            title={t("seasonReview.departures", { count: transfers.departures.length })}
            moves={transfers.departures}
            lineKey="seasonReview.departureLine"
          />
        </>
      ) : null}
      <TransferTotals ctx={ctx} transfers={transfers} />
    </Section>
  );
}

function FinanceRows({ ctx, finances }: { ctx: ReviewContext; finances: SeasonFinances }) {
  const { formatMoney, t } = ctx;
  const feesPaid = finances.transferFeesPaid;
  const feesReceived = finances.transferFeesReceived;
  return (
    <ul className="space-y-0.5">
      <Line>{t("seasonReview.finances.income", { amount: formatMoney(finances.income) })}</Line>
      <Line>{t("seasonReview.finances.expenses", { amount: formatMoney(finances.expenses) })}</Line>
      <Line>
        {t("seasonReview.finances.wages", {
          players: formatMoney(finances.playerWages),
          staff: formatMoney(finances.staffWages),
        })}
      </Line>
      {(feesPaid !== 0 || feesReceived !== 0) && (
        <Line>
          {t("seasonReview.finances.fees", {
            paid: formatMoney(feesPaid),
            received: formatMoney(feesReceived),
          })}
        </Line>
      )}
      <Line>
        {t(
          finances.netCashMovement >= 0
            ? "seasonReview.finances.netUp"
            : "seasonReview.finances.netDown",
          { amount: formatMoney(Math.abs(finances.netCashMovement)) },
        )}
      </Line>
      <Line>
        {t("seasonReview.finances.closing", { amount: formatMoney(finances.closingCash) })}
      </Line>
    </ul>
  );
}

export function FinancesSection({ ctx }: { ctx: ReviewContext }) {
  const { review, t } = ctx;
  if (!review.finances) return null;
  return (
    <Section title={t("seasonReview.finances.title")}>
      <FinanceRows ctx={ctx} finances={review.finances} />
      <p className="mt-1 text-caption text-fg-muted">{t("seasonReview.finances.note")}</p>
    </Section>
  );
}

/** Names the detail an old review no longer carries, so its absence is not read as nothing happening. */
export function CompactedNote({ ctx }: { ctx: ReviewContext }) {
  const { review, t } = ctx;
  if (review.compacted.length === 0) return null;
  return (
    <p role="note" className="text-caption text-fg-muted">
      {t("seasonReview.compacted", {
        parts: review.compacted.map((part) => t(`seasonReview.part.${part}`)).join(", "),
      })}
    </p>
  );
}
