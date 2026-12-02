import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import React from "react";
import ReactDOM from "react-dom/client";

import { ThemeProvider } from "../../context/ThemeContext";
import { changeAppLanguage, type SupportedLanguageCode } from "../../i18n";
import { STYLE_GUIDE_THEME_KEY, type StyleGuideOptions } from "../styleGuide/styleGuideOptions";
import { fixtureHandlers, menuHandlers } from "./fixtureAnswers";
import { gameState } from "./fixture.generated";
import { createHarnessIpc } from "./harnessIpc";
import { elementsPastEdge } from "./layoutProbe";
import type { HarnessPage } from "./harnessPage";
import { handlersForState, type HarnessState } from "./harnessState";
import { PageHarness } from "./PageHarness";

declare global {
  interface Window {
    /** What a screenshot or layout script reads once the page has settled. */
    __pageHarness?: { unanswered: string[]; pastEdge: () => string[] };
  }
}

/** Mounts `page` on the fixture career with the backend mocked: invoke, events and the window. */
export async function mountPageHarness(
  root: HTMLElement,
  page: HarnessPage,
  options: StyleGuideOptions,
  language: SupportedLanguageCode,
  state: HarnessState = "populated",
): Promise<void> {
  await changeAppLanguage(language);
  const ipc = createHarnessIpc(
    handlersForState(
      page === "mainMenu" ? menuHandlers(options, language) : fixtureHandlers(options, language),
      state,
    ),
  );
  mockWindows("main");
  mockIPC(ipc.handle, { shouldMockEvents: true });
  window.__pageHarness = { unanswered: ipc.unanswered, pastEdge: () => elementsPastEdge(root) };

  const manager = gameState.manager;
  ReactDOM.createRoot(root).render(
    <React.StrictMode>
      <ThemeProvider storageKey={STYLE_GUIDE_THEME_KEY}>
        <PageHarness page={page} managerName={`${manager.first_name} ${manager.last_name}`} />
      </ThemeProvider>
    </React.StrictMode>,
  );
}
