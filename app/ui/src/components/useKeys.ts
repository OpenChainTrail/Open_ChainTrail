// Which free keys are saved on this computer.

import { useEffect, useState } from "react";
import { call } from "../api/client";
import type { SettingsView } from "../api/types";
import { onKeysChanged } from "../lib/keys";

/** The saved keys (never the keys themselves), read again whenever one is saved. */
export function useKeys(): SettingsView | null {
  const [s, setS] = useState<SettingsView | null>(null);
  useEffect(() => {
    const read = () => call("settings_get", {}).then(setS, () => setS(null));
    void read();
    return onKeysChanged(() => void read());
  }, []);
  return s;
}
