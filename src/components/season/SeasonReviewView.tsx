import { milestoneSentence } from "../../lib/milestoneSentence";
import type { PlayerLine, SeasonReview } from "../../services/seasonReviewService";
import { Badge, Card, CardBody, CardHeader } from "../ui";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

interface SeasonReviewViewProps {
  review: SeasonReview;
  clubName: (clubId: string) => string;
  competitionName: (competitionId: string, fallback: string) => string;
  formatDate: (date: string) => string;
  formatMoney: (amount: number) => string;
  t: TranslateFn;
}

const LISTED_MOVES = 5;
const PART_KEYS = ["transfers", "academyBreakthrough", "mostImproved", "bestRated"] as const;

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="border-t border-line pt-3">
      <h3 className="mb-1 text-caption font-heading font-bold uppercase tracking-label text-fg-muted">
        {title}
      </h3>
      {children}
    </section>
  );
}

function Line({ children }: { children: React.ReactNode }) {
  return <li className="text-body text-fg">{children}</li>;
}

/** The review of one finished season, in words and figures; every part is the backend's, none computed here. */
export default function SeasonReviewView({
  review,
  clubName,
  competitionName,
  formatDate,
  formatMoney,
  t,
}: SeasonReviewViewProps) {
  const league = review.league;
  const leagueName = league ? competitionName(league.competitionId, league.name) : "";
  const nextLeague = competitionName(review.nextDivisionId, review.nextDivisionName);
  const people: [string, PlayerLine | null, string][] = [
    ["topScorer", review.topScorer, "seasonReview.topScorer"],
    ["assistLeader", review.assistLeader, "seasonReview.assistLeader"],
    ["bestRated", review.bestRated, "seasonReview.bestRated"],
    ["academyBreakthrough", review.academyBreakthrough, "seasonReview.breakthrough"],
    ["mostImproved", review.mostImproved, "seasonReview.mostImproved"],
  ];
  const shownPeople = people.filter(([, line]) => line);
  const missing = review.unavailable.filter((part) =>
    (PART_KEYS as readonly string[]).includes(part),
  );
  const win = review.largestWin;
  const transfers = review.transfers;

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

          {league && (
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
                  <Badge>
                    {t(`seasonReview.move.${review.divisionMove}`, { league: nextLeague })}
                  </Badge>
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
          )}

          {review.objectives.length > 0 && (
            <Section title={t("seasonReview.objectives")}>
              <ul className="space-y-1">
                {review.objectives.map((objective) => (
                  <Line key={objective.objectiveType}>
                    {t(`boardObjectives.objective.${objective.objectiveType}`, {
                      target: objective.target,
                    })}
                    {" — "}
                    <strong>
                      {t(
                        objective.met
                          ? "seasonReview.objectiveMet"
                          : "seasonReview.objectiveMissed",
                      )}
                    </strong>
                  </Line>
                ))}
              </ul>
            </Section>
          )}

          {review.competitions.length > 0 && (
            <Section title={t("seasonReview.competitions")}>
              <ul className="space-y-1">
                {review.competitions.map((competition) => {
                  const name = competitionName(competition.competitionId, competition.name);
                  return (
                    <Line key={competition.competitionId}>
                      {competition.won
                        ? t("seasonReview.competitionWon", { competition: name })
                        : t("seasonReview.competitionLost", {
                            competition: name,
                            champion: competition.championName,
                          })}
                    </Line>
                  );
                })}
              </ul>
            </Section>
          )}

          {(shownPeople.length > 0 || win) && (
            <Section title={t("seasonReview.people")}>
              <ul className="space-y-1">
                {shownPeople.map(([key, line]) => (
                  <Line key={key}>
                    {t(
                      key === "bestRated"
                        ? "seasonReview.bestRated"
                        : (people.find((p) => p[0] === key)?.[2] ?? ""),
                      {
                        name: line?.name ?? "",
                        value:
                          key === "bestRated"
                            ? (line?.value ?? 0).toFixed(2)
                            : Math.round(line?.value ?? 0),
                        apps: line?.appearances ?? 0,
                      },
                    )}
                  </Line>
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
            </Section>
          )}

          {review.milestones.length > 0 && (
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
          )}

          {transfers && (
            <Section title={t("seasonReview.transfers")}>
              {(
                [
                  ["arrivals", transfers.arrivals, "seasonReview.arrivalLine"],
                  ["departures", transfers.departures, "seasonReview.departureLine"],
                ] as const
              ).map(([key, moves, lineKey]) => (
                <div key={key} className="mb-1">
                  <p className="text-body font-semibold text-fg">
                    {t(`seasonReview.${key}`, { count: moves.length })}
                  </p>
                  <ul className="space-y-0.5">
                    {moves.slice(0, LISTED_MOVES).map((move) => (
                      <Line key={`${move.playerId}-${move.date}`}>
                        {t(lineKey, { name: move.name, club: clubName(move.otherClubId) })}
                        {move.loan ? ` · ${t("seasonReview.onLoan")}` : ""}
                        {move.fee !== null && !move.loan ? ` · ${formatMoney(move.fee)}` : ""}
                      </Line>
                    ))}
                  </ul>
                </div>
              ))}
              <p className="text-body text-fg">
                {t(
                  transfers.netFeesReceived >= 0
                    ? "seasonReview.netReceived"
                    : "seasonReview.netPaid",
                  {
                    amount: formatMoney(Math.abs(transfers.netFeesReceived)),
                  },
                )}
              </p>
              <p className="text-caption text-fg-muted">{t("seasonReview.transfersNote")}</p>
            </Section>
          )}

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
          </Section>
        </div>
      </CardBody>
    </Card>
  );
}
