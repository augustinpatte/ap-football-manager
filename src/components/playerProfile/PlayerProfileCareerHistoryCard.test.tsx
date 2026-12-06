import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { CareerBackgroundData, CareerEntry } from "../../store/gameStore";
import PlayerProfileCareerHistoryCard from "./PlayerProfileCareerHistoryCard";

const t = (key: string) => key;

const background: CareerBackgroundData = {
  scope: "league",
  spells: [
    { season: 2016, club_name: "AS Monaco", appearances: 29, goals: 15 },
    { season: 2017, club_name: "Paris Saint-Germain", loan: true, appearances: 27, goals: 13 },
    { season: 2013, club_name: "", youth: true },
  ],
};

const rowOf = (club: string) => within(screen.getByText(club).closest("tr") as HTMLElement);

const entry = (season: number, synthetic?: boolean): CareerEntry => ({
  season,
  team_id: "club",
  team_name: "Club FC",
  appearances: 20,
  goals: 2,
  assists: 1,
  ...(synthetic === undefined ? {} : { synthetic }),
});

describe("PlayerProfileCareerHistoryCard", () => {
  /** Given generated and played seasons, when the card renders, then only the generated ones are marked and the note explains why. */
  it("marks generated seasons as simulated and says they are not real records", () => {
    render(
      <PlayerProfileCareerHistoryCard career={[entry(2024, true), entry(2025, false)]} t={t} />,
    );

    expect(screen.getAllByText("playerProfile.careerSimulated")).toHaveLength(1);
    expect(screen.getByText("playerProfile.careerSimulatedNote")).toBeInTheDocument();
  });

  /** Given a career from a save that predates the flag, when the card renders, then nothing is marked. */
  it("does not mark entries of older saves", () => {
    render(<PlayerProfileCareerHistoryCard career={[entry(2024), entry(2025)]} t={t} />);

    expect(screen.queryByText("playerProfile.careerSimulated")).not.toBeInTheDocument();
    expect(screen.queryByText("playerProfile.careerSimulatedNote")).not.toBeInTheDocument();
  });

  /**
   * Given a real player whose earlier career is unavailable and who has no season in this game yet
   * When the card renders
   * Then it states that no verified record exists, instead of the empty "first season" line or a table.
   */
  it("states that no verified earlier career exists, rather than showing none silently", () => {
    render(<PlayerProfileCareerHistoryCard career={[]} earlierCareer="unavailable" t={t} />);

    expect(screen.getByText("playerProfile.careerUnavailable")).toBeInTheDocument();
    expect(screen.queryByText("playerProfile.noCareer")).not.toBeInTheDocument();
  });

  /**
   * Given a player whose earlier career is unavailable and a season he played in this game
   * When the card renders
   * Then the played season is listed and the unavailable note stays, so the table is not read as his whole career.
   */
  it("keeps the unavailable note beside seasons played in this game", () => {
    render(
      <PlayerProfileCareerHistoryCard
        career={[entry(2026, false)]}
        earlierCareer="unavailable"
        t={t}
      />,
    );

    expect(screen.getByText("2026/2027")).toBeInTheDocument();
    expect(screen.getByText("playerProfile.careerUnavailable")).toBeInTheDocument();
  });

  /**
   * Given a player of a generated world (or a save from before provenance)
   * When the card renders with no provenance
   * Then the empty state is the ordinary one and no unavailable note appears.
   */
  it("keeps the ordinary empty state for a generated career", () => {
    render(<PlayerProfileCareerHistoryCard career={[]} t={t} />);

    expect(screen.getByText("playerProfile.noCareer")).toBeInTheDocument();
    expect(screen.queryByText("playerProfile.careerUnavailable")).not.toBeInTheDocument();
  });

  /**
   * Given a real player with a recorded past
   * When the card renders
   * Then each spell shows its season, club, loan or youth mark and league figures, the unrecorded
   * figures and club name are said to be unrecorded rather than shown as zero, and the "no
   * verified record" note is gone.
   */
  it("shows the recorded past without turning unknown figures into zeros", () => {
    render(
      <PlayerProfileCareerHistoryCard
        career={[]}
        earlierCareer="unavailable"
        background={background}
        careerStartYear={2026}
        t={t}
      />,
    );

    expect(screen.getByRole("rowheader", { name: /Paris Saint-Germain/ })).toBeInTheDocument();
    expect(screen.getByText("playerProfile.background.dashNote")).toBeInTheDocument();
    expect(rowOf("Paris Saint-Germain").getByText("2017/2018")).toBeInTheDocument();
    expect(rowOf("Paris Saint-Germain").getByText("playerProfile.background.loan")).toBeVisible();
    expect(rowOf("Paris Saint-Germain").getByText("27")).toBeInTheDocument();
    const youth = rowOf("playerProfile.background.unnamedClub");
    expect(youth.getByText("playerProfile.background.youth")).toBeVisible();
    expect(youth.getAllByText("playerProfile.background.notRecorded")).toHaveLength(2);
    expect(youth.queryByText("0")).not.toBeInTheDocument();
    expect(screen.queryByText("playerProfile.careerUnavailable")).not.toBeInTheDocument();
    expect(screen.queryByText("playerProfile.noCareer")).not.toBeInTheDocument();
  });

  /**
   * Given a recorded past of league figures that stops two seasons before this career began
   * When the card renders
   * Then it says the figures are league matches only and that nothing later is recorded.
   */
  it("says what the figures cover and where the record stops", () => {
    const t2 = (key: string, options?: Record<string, string | number>) =>
      options?.season ? `${key}:${options.season}` : key;
    render(
      <PlayerProfileCareerHistoryCard
        career={[]}
        background={background}
        careerStartYear={2026}
        t={t2}
      />,
    );

    expect(screen.getByText("playerProfile.background.leagueOnly")).toBeInTheDocument();
    expect(screen.getByText("playerProfile.background.endsAfter:2017/2018")).toBeInTheDocument();
  });

  /**
   * Given a record reaching the season just before this career
   * When the card renders
   * Then no gap is announced.
   */
  it("announces no gap when the record reaches the season before the career", () => {
    render(
      <PlayerProfileCareerHistoryCard
        career={[]}
        background={{
          scope: "all_competitions",
          spells: [{ season: 2025, club_name: "A", appearances: 1, goals: 0 }],
        }}
        careerStartYear={2026}
        t={t}
      />,
    );

    expect(screen.getByText("playerProfile.background.allCompetitions")).toBeInTheDocument();
    // A recorded zero is a fact and is shown as one.
    expect(rowOf("A").getByText("0")).toBeInTheDocument();
    expect(rowOf("A").queryByText("playerProfile.background.notRecorded")).not.toBeInTheDocument();
    expect(screen.queryByText("playerProfile.background.endsAfter")).not.toBeInTheDocument();
    expect(screen.queryByText("playerProfile.assists")).not.toBeInTheDocument();
    expect(screen.queryByText("playerProfile.background.dashNote")).not.toBeInTheDocument();
  });

  /**
   * Given a recorded past and a season played in this career
   * When the card renders
   * Then the two are listed apart, under their own headings.
   */
  it("keeps the recorded past apart from the seasons played in this career", () => {
    render(
      <PlayerProfileCareerHistoryCard
        career={[entry(2026, false)]}
        earlierCareer="unavailable"
        background={background}
        careerStartYear={2026}
        t={t}
      />,
    );

    const past = screen.getByRole("table", { name: "playerProfile.background.title" });
    const played = screen.getByRole("table", { name: "playerProfile.background.inThisCareer" });
    expect(within(played).getByText("Club FC")).toBeInTheDocument();
    expect(within(past).queryByText("Club FC")).not.toBeInTheDocument();
    expect(screen.queryByText("playerProfile.careerUnavailable")).not.toBeInTheDocument();
  });

  /**
   * Given a source that records assists for a spell
   * When the card renders
   * Then an assists column shows them.
   */
  it("shows assists when the source records them", () => {
    render(
      <PlayerProfileCareerHistoryCard
        career={[]}
        background={{
          scope: "all_competitions",
          spells: [{ season: 2024, club_name: "A", appearances: 30, goals: 7, assists: 12 }],
        }}
        careerStartYear={2026}
        t={t}
      />,
    );

    expect(screen.getByText("playerProfile.assists")).toBeInTheDocument();
    expect(rowOf("A").getByText("12")).toBeInTheDocument();
  });
});
