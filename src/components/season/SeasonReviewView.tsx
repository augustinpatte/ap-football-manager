import type { SeasonReview } from "../../services/seasonReviewService";
import { Badge, Card, CardBody, CardHeader } from "../ui";
import {
  CompactedNote,
  CompetitionsSection,
  FinancesSection,
  MilestonesSection,
  PeopleSection,
  type ReviewContext,
  Section,
  type TranslateFn,
  TransfersSection,
} from "./SeasonReviewSections";

interface SeasonReviewViewProps {
  review: SeasonReview;
  clubName: (clubId: string) => string;
  competitionName: (competitionId: string, fallback: string) => string;
  roundName: (name: string) => string;
  formatDate: (date: string) => string;
  formatMoney: (amount: number) => string;
  t: TranslateFn;
}

/** Parts of the review that can be unavailable, with the key of the name the note gives them. */
const PART_KEYS = [
  "transfers",
  "academyBreakthrough",
  "mostImproved",
  "bestRated",
  "leaders",
  "leadersCoverage",
  "finances",
] as const;

function LeagueSection({ ctx }: { ctx: ReviewContext }) {
  const { review, competitionName, t } = ctx;
  const league = review.league;
  if (!league) return null;
  const leagueName = competitionName(league.competitionId, league.name);
  const nextLeague = competitionName(review.nextDivisionId, review.nextDivisionName);
  return (
    <Section title={leagueName}>
      <p className="text-lead font-heading font-bold text-fg">
        {t("seasonReview.league", {
          position: league.position,
          teams: league.teams,
          league: leagueName,
          points: league.points,
          won: league.won,
          drawn: league.drawn,
          lost: league.lost,
          gf: league.goalsFor,
          ga: league.goalsAgainst,
        })}
      </p>
      <p className="text-body text-fg-muted">
        {t("seasonReview.champions", { club: league.championName })}
      </p>
      {review.sealed && (
        <p className="mt-1 flex items-center gap-2 text-body text-fg">
          <Badge>{t(`seasonReview.move.${review.divisionMove}`, { league: nextLeague })}</Badge>
        </p>
      )}
      {review.previous && (
        <p className="mt-1 text-caption text-fg-muted">
          {t("seasonReview.previous", {
            season: review.previous.season,
            from: review.previous.position,
            to: league.position,
            pointsFrom: review.previous.points,
            pointsTo: league.points,
          })}
        </p>
      )}
    </Section>
  );
}

function ObjectivesSection({ ctx }: { ctx: ReviewContext }) {
  const { review, t } = ctx;
  if (review.objectives.length === 0) return null;
  return (
    <Section title={t("seasonReview.objectives")}>
      <ul className="space-y-1">
        {review.objectives.map((objective) => (
          <li key={objective.objectiveType} className="text-body text-fg">
            {t(`boardObjectives.objective.${objective.objectiveType}`, {
              target: objective.target,
            })}
            {" — "}
            <strong>
              {t(objective.met ? "seasonReview.objectiveMet" : "seasonReview.objectiveMissed")}
            </strong>
          </li>
        ))}
      </ul>
    </Section>
  );
}

function SquadSection({ ctx }: { ctx: ReviewContext }) {
  const { review, t } = ctx;
  const missing = review.unavailable.filter((part) =>
    (PART_KEYS as readonly string[]).includes(part),
  );
  return (
    <Section title={t("seasonReview.squadTitle")}>
      <p className="text-body text-fg">
        {t("seasonReview.squad", {
          arrived: review.squad.arrived,
          left: review.squad.left,
          promoted: review.squad.promotedFromAcademy,
        })}
      </p>
      {missing.length > 0 && (
        <p role="note" className="mt-1 text-caption text-fg-muted">
          {t("seasonReview.unavailable", {
            parts: missing.map((part) => t(`seasonReview.part.${part}`)).join(", "),
          })}
        </p>
      )}
      <CompactedNote ctx={ctx} />
    </Section>
  );
}

/** The review of one finished season, in words and figures; every part is the backend's, none computed here. */
export default function SeasonReviewView(props: SeasonReviewViewProps) {
  const ctx: ReviewContext = props;
  const { review, formatDate, t } = props;
  return (
    <Card>
      <CardHeader>
        <span>
          {t("seasonReview.title")}:{" "}
          {t("seasonReview.subtitle", { club: review.clubName, season: review.season })}
        </span>
      </CardHeader>
      <CardBody>
        <div className="flex flex-col gap-3">
          {review.partialTenure && review.managerFrom && (
            <p role="note" className="text-caption text-fg-muted">
              {t("seasonReview.partialTenure", { date: formatDate(review.managerFrom) })}
            </p>
          )}
          <LeagueSection ctx={ctx} />
          <ObjectivesSection ctx={ctx} />
          <CompetitionsSection ctx={ctx} />
          <PeopleSection ctx={ctx} />
          <MilestonesSection ctx={ctx} />
          <TransfersSection ctx={ctx} />
          <FinancesSection ctx={ctx} />
          <SquadSection ctx={ctx} />
        </div>
      </CardBody>
    </Card>
  );
}
