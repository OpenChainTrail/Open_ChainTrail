// A settings file that cannot be read: nothing can be saved over it (it may hold keys and a
// proxy), so what to do about it is offered here, with the folder it is in.

import { useState } from "react";
import { call } from "../api/client";
import type { SettingsView } from "../api/types";
import { ErrorBox } from "./bits";

export function DamagedSettings({ settings, onSaved }: { settings: SettingsView; onSaved: (v: SettingsView) => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  if (settings.set_aside)
    return (
      <div className="callout" role="status" data-settings-aside>
        The damaged settings file is now “{settings.set_aside}”, in the same folder; it still holds what it held, keys included. Save your keys and, if you used
        one, your proxy again below, then close OpenChainTrail and open it again: until then nothing is sent.
      </div>
    );
  if (!settings.damaged_in) return null;
  const aside = async () => {
    setError(null);
    setBusy(true);
    try {
      onSaved(await call("settings_set_aside", {}));
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="callout sanctions" role="alert" data-settings-damaged>
      <p style={{ margin: 0 }}>
        <strong>The settings file is damaged and cannot be read.</strong> It is “settings.json” in <span className="mono">{settings.damaged_in}</span>. It may hold
        your keys and a proxy, so nothing is written over it, and no lookup is sent, as OpenChainTrail cannot know whether you asked for a proxy. Set it aside to
        start with fresh settings; the file is kept.
      </p>
      <div className="actions">
        <button type="button" className="btn primary" onClick={() => void aside()} disabled={busy}>
          Set it aside and start fresh
        </button>
      </div>
      <ErrorBox error={error} />
    </div>
  );
}
