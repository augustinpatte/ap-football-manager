import { seasonLabel } from "../../lib/seasonLabel";
import type { BackgroundSpellData, CareerBackgroundData } from "../../store/gameStore";
import { Badge } from "../ui";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

interface PlayerProfileRecordedPastProps {
  background: CareerBackgroundData;
  /** The calendar year the career began in; a record stopping earlier than the season before it
   * is said to stop there. */
  careerStartYear?: number;
  headingId: string;
  t: TranslateFn;
}

function Count({ value, t }: { value: number | null | undefined; t: TranslateFn }) {
  if (value !== null && value !== undefined) return <>{value}</>;
  return (
    <>
      <span aria-hidden="true">—</span>
      <span className="sr-only">{t("playerProfile.background.notRecorded")}</span>
    </>
  );
}

function SpellRow({
  spell,
  withAssists,
  t,
}: {
  spell: BackgroundSpellData;
  withAssists: boolean;
  t: TranslateFn;
}) {
  const club = spell.club_name || t("playerProfile.background.unnamedClub");
  return (
    <tr>
      <th scope="row" className="py-2 pr-4 text-left font-semibold text-fg">
        <span className="mr-2 break-words">{club}</span>{" "}
        {spell.loan && (
          <Badge className="mr-1 align-middle">{t("playerProfile.background.loan")}</Badge>
        )}{" "}
        {spell.youth && (
          <Badge className="align-middle">{t("playerProfile.background.youth")}</Badge>
        )}
      </th>
      <td className="py-2 pl-2 text-right text-fg-muted tabular-nums">
        {seasonLabel(spell.season)}
      </td>
      <td className="py-2 pl-2 text-right text-fg-muted tabular-nums">
        <Count value={spell.appearances} t={t} />
      </td>
      <td className="py-2 pl-2 text-right text-fg-muted tabular-nums">
        <Count value={spell.goals} t={t} />
      </td>
      {withAssists && (
        <td className="py-2 pl-2 text-right text-fg-muted tabular-nums">
          <Count value={spell.assists} t={t} />
        </td>
      )}
    </tr>
  );
}

/** What an imported source records of a real player's career before this game, as it states it. */
export default function PlayerProfileRecordedPast({
  background,
  careerStartYear,
  headingId,
  t,
}: PlayerProfileRecordedPastProps) {
  const { spells, scope } = background;
  const withAssists = spells.some((spell) => spell.assists !== null && spell.assists !== undefined);
  const last = Math.max(...spells.map((spell) => spell.season));
  const stopsEarly = careerStartYear !== undefined && last < careerStartYear - 1;
  const unknown = (value: number | null | undefined) => value === null || value === undefined;
  const hasUnknown = spells.some(
    (spell) =>
      unknown(spell.appearances) || unknown(spell.goals) || (withAssists && unknown(spell.assists)),
  );
  return (
    <section>
      <h4
        id={headingId}
        className="mb-2 text-caption font-heading font-bold uppercase tracking-label text-fg-muted"
      >
        {t("playerProfile.background.title")}
      </h4>
      <table aria-labelledby={headingId} className="w-full table-fixed text-caption">
        <thead>
          <tr className="border-b border-line text-fg-muted">
            <th scope="col" className="pb-2 pr-4 text-left font-bold">
              {t("common.team")}
            </th>
            <th scope="col" className="pb-2 pl-2 w-[22%] text-right font-bold">
              {t("playerProfile.season")}
            </th>
            <th scope="col" className="pb-2 pl-2 w-[13%] text-right font-bold">
              {t("playerProfile.apps")}
            </th>
            <th scope="col" className="pb-2 pl-2 w-[13%] text-right font-bold">
              {t("playerProfile.goals")}
            </th>
            {withAssists && (
              <th scope="col" className="pb-2 pl-2 w-[13%] text-right font-bold">
                {t("playerProfile.assists")}
              </th>
            )}
          </tr>
        </thead>
        <tbody className="divide-y divide-line">
          {spells.map((spell, index) => (
            <SpellRow
              key={`${spell.season}-${spell.club_name}-${index}`}
              spell={spell}
              withAssists={withAssists}
              t={t}
            />
          ))}
        </tbody>
      </table>
      {hasUnknown && (
        <p className="mt-3 text-caption text-fg-muted">{t("playerProfile.background.dashNote")}</p>
      )}
      <p className="mt-3 text-caption text-fg-muted">
        {t(
          scope === "league"
            ? "playerProfile.background.leagueOnly"
            : "playerProfile.background.allCompetitions",
        )}
      </p>
      {stopsEarly && (
        <p className="mt-1 text-caption text-fg-muted">
          {t("playerProfile.background.endsAfter", { season: seasonLabel(last) })}
        </p>
      )}
    </section>
  );
}
