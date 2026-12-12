import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

import type { GameStateData } from "../../store/gameStore";
import { FOCUS } from "../analysis/shared";

const MATCHES_SHOWN = 8;

/** Accents and case do not keep a name from being found. */
const fold = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();

/** Finds a player by name to add to the comparison. */
export default function PlayerPicker({
  gameState,
  chosen,
  onPick,
}: {
  gameState: GameStateData;
  chosen: string[];
  onPick: (playerId: string) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const [search, setSearch] = useState("");
  const needle = fold(search.trim());
  const found =
    needle.length < 2
      ? []
      : gameState.players
          .filter(
            (p) =>
              !chosen.includes(p.id) &&
              (fold(p.full_name).includes(needle) || fold(p.match_name).includes(needle)),
          )
          .slice(0, MATCHES_SHOWN);
  const clubOf = (teamId: string | null) =>
    gameState.teams.find((team) => team.id === teamId)?.name ?? t("common.freeAgent");
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-body text-fg-muted">
        {t("analysis.compare.add")}
      </label>
      <input
        id={id}
        type="search"
        value={search}
        onChange={(e) => setSearch(e.target.value)}
        placeholder={t("analysis.compare.searchHint")}
        className={`w-full max-w-sm rounded-md border border-line bg-panel px-3 py-1.5 text-body text-fg ${FOCUS}`}
      />
      {needle.length >= 2 && found.length === 0 && (
        <p role="status" className="text-caption text-fg-muted">
          {t("analysis.compare.noMatch")}
        </p>
      )}
      <ul className="flex flex-col">
        {found.map((player) => (
          <li key={player.id}>
            <button
              type="button"
              onClick={() => {
                onPick(player.id);
                setSearch("");
              }}
              className={`w-full rounded-sm px-2 py-1 text-left text-body text-fg hover:bg-sunken ${FOCUS}`}
            >
              {player.full_name} <span className="text-fg-muted">· {clubOf(player.team_id)}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
