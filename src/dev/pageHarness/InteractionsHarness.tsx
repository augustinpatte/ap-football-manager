import InteractionLauncher from "../../components/interactions/InteractionLauncher";
import type { InteractionKind } from "../../services/interactionService";

const KINDS: InteractionKind[] = [
  "teamMeeting",
  "preMatchTalk",
  "halfTimeTalk",
  "postMatchTalk",
  "preMatchPress",
  "postMatchPress",
];

/**
 * The six occasions on which the manager speaks, each through the launcher the game uses, so a
 * capture shows the real buttons and dialogs. The answers come from the fixture (the IPC is mocked):
 * this is not the native window and proves nothing about the backend.
 */
export function InteractionsHarness() {
  return (
    <main className="mx-auto flex max-w-page flex-col gap-4 p-6">
      {KINDS.map((kind) => (
        <section key={kind} className="rounded-lg border border-line bg-panel p-4">
          <InteractionLauncher
            target={{
              kind,
              competitionId: "league",
              fixtureId: kind === "teamMeeting" ? null : "fx",
            }}
          />
        </section>
      ))}
    </main>
  );
}
