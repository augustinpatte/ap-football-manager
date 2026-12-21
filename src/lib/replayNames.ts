/** Every player the game knows, so a stored replay (which has no match snapshot) is still named. */
export function gamePlayerNames(
  players: ReadonlyArray<{ id: string; match_name?: string; full_name: string }>,
): Record<string, string> {
  return Object.fromEntries(
    players.map((player) => [player.id, player.match_name || player.full_name]),
  );
}
