import { useEffect, lazy, Suspense } from "react";
import { BrowserRouter, Routes, Route } from "react-router-dom";
import { isTauri } from "@tauri-apps/api/core";
import { useSettingsStore } from "./store/settingsStore";
import i18n, { changeAppLanguage } from "./i18n";
import { PRODUCT_NAME } from "./lib/product";
import { formatAppVersion } from "./lib/appVersion";
import { rootFontSizeFor } from "./lib/uiScale";
import AppCloseGuard from "./components/app/AppCloseGuard";
import AutoSaveFailureNotice from "./components/app/AutoSaveFailureNotice";
import { setQuitMenuText } from "./services/sessionService";
import "./App.css";

const MainMenu = lazy(() => import("./pages/MainMenu"));
const TeamSelection = lazy(() => import("./pages/TeamSelection"));
const Dashboard = lazy(() => import("./pages/Dashboard"));
const MatchSimulation = lazy(() => import("./pages/MatchSimulation"));
const Settings = lazy(() => import("./pages/Settings"));
const SimLab = lazy(() => import("./pages/SimLab"));
const WorldEditorPage = lazy(() => import("./pages/WorldEditor"));

function LazyFallback() {
  return (
    <div className="min-h-screen bg-gray-100 dark:bg-navy-900 flex items-center justify-center">
      <div className="w-8 h-8 border-4 border-primary-500 border-t-transparent rounded-full animate-spin" />
    </div>
  );
}

function App() {
  const { settings, loaded, loadSettings } = useSettingsStore();

  useEffect(() => {
    if (!loaded) loadSettings();
  }, [loaded, loadSettings]);

  // The static title in tauri.conf.json cannot carry the channel/commit, so the
  // real one is applied here from the build-time version constants.
  useEffect(() => {
    if (!isTauri()) return;

    void (async () => {
      try {
        const { getCurrentWindow } = await import("@tauri-apps/api/window");
        await getCurrentWindow().setTitle(`${PRODUCT_NAME} ${formatAppVersion()}`);
      } catch (error) {
        console.error("Failed to set window title:", error);
      }
    })();
  }, []);

  // The Quit item in the application menu is the app's own (so a quit can be held over unsaved
  // play); the OS cannot translate it, so it is labelled here. It follows i18next's own language
  // change, not the setting, because the setting changes first and the bundle loads after it.
  useEffect(() => {
    if (!isTauri() || !loaded) return;
    const label = () =>
      void setQuitMenuText(i18n.t("app.quitMenu", { name: PRODUCT_NAME })).catch(() => undefined);
    label();
    i18n.on("languageChanged", label);
    return () => i18n.off("languageChanged", label);
  }, [loaded]);

  useEffect(() => {
    const size = rootFontSizeFor(settings.ui_scale);
    document.documentElement.style.fontSize = size;
  }, [settings.ui_scale]);

  useEffect(() => {
    document.documentElement.classList.toggle("high-contrast", settings.high_contrast);
  }, [settings.high_contrast]);

  // Apply saved language from settings once loaded (overrides OS detection)
  useEffect(() => {
    if (loaded && settings.language && settings.language !== i18n.language) {
      void changeAppLanguage(settings.language);
    }
  }, [loaded, settings.language]);

  return (
    <BrowserRouter>
      <AppCloseGuard />
      <AutoSaveFailureNotice />
      <Suspense fallback={<LazyFallback />}>
        <Routes>
          <Route path="/" element={<MainMenu />} />
          <Route path="/select-team" element={<TeamSelection />} />
          <Route path="/dashboard" element={<Dashboard />} />
          <Route path="/match" element={<MatchSimulation />} />
          <Route path="/settings" element={<Settings />} />
          <Route path="/sim-lab" element={<SimLab />} />
          <Route path="/world-editor" element={<WorldEditorPage />} />
        </Routes>
      </Suspense>
    </BrowserRouter>
  );
}

export default App;
