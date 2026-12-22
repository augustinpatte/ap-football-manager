import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";

import { FM24_WORLD_ID } from "../../lib/product";
import { WORLD_IMPORT_OFFERED } from "../../lib/worldImport";
import {
  findFm24WorldSource,
  getFm24InstallStatus,
  installFm24World,
  listWorldDatabases,
  type WorldDatabaseInfo,
} from "../../services/worldDatabaseService";
import { failureText } from "../../utils/failureText";

export const DEMO_ID = "random";

/** The worlds on this machine, the state of the FM24 install, and building it from world.db. */
export function useWorldDatabases() {
  const { t } = useTranslation();
  const [worlds, setWorlds] = useState<WorldDatabaseInfo[] | null>(null);
  const [selectedId, setSelectedId] = useState<string>(DEMO_ID);
  const [installing, setInstalling] = useState(false);
  const [outdated, setOutdated] = useState(false);
  const [historyPlayers, setHistoryPlayers] = useState<number | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async (): Promise<WorldDatabaseInfo[]> => {
    try {
      const found = await listWorldDatabases();
      setWorlds(found);
      try {
        const status = await getFm24InstallStatus();
        setOutdated(status.outdated);
        setHistoryPlayers(status.historyPlayers ?? null);
      } catch {
        setOutdated(false);
        setHistoryPlayers(undefined);
      }
      return found;
    } catch (failure) {
      console.error("Failed to list worlds:", failure);
      setWorlds([]);
      return [];
    }
  }, []);

  useEffect(() => {
    void refresh().then((found) => {
      // A local world that is already installed is what this player came to play.
      const local = found.find((world) => world.world_id === FM24_WORLD_ID);
      if (local) setSelectedId(local.id);
    });
  }, [refresh]);

  const fm24 = worlds?.find((world) => world.world_id === FM24_WORLD_ID) ?? null;
  // Without the import card, an FM24 world already on this machine is listed like any other file.
  const others = (worlds ?? []).filter(
    (world) => world.id !== DEMO_ID && (!WORLD_IMPORT_OFFERED || world.world_id !== FM24_WORLD_ID),
  );

  const handleInstall = async (choose = false) => {
    setInstalling(true);
    setError(null);
    try {
      let source = choose ? null : await findFm24WorldSource();
      if (!source) {
        const picked = await open({
          filters: [{ name: "world.db", extensions: ["db"] }],
          multiple: false,
          title: t("apfmWorld.chooseSource"),
        });
        if (typeof picked !== "string") return;
        source = picked;
      }
      await installFm24World(source);
      const found = await refresh();
      const local = found.find((world) => world.world_id === FM24_WORLD_ID);
      if (local) setSelectedId(local.id);
    } catch (failure) {
      setError(failureText(failure));
    } finally {
      setInstalling(false);
    }
  };

  return {
    importOffered: WORLD_IMPORT_OFFERED,
    worlds,
    fm24,
    others,
    selectedId,
    setSelectedId,
    installing,
    outdated,
    historyPlayers,
    error,
    handleInstall,
  };
}
