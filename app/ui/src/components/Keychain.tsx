// Where the API keys are kept (ADR-0172): the operating system's keychain, or, where that cannot be used,
// the settings file as plain text. Said beside every key, because the two are not equally safe.

import { useState } from "react";
import { call } from "../api/client";
import type { SettingsView } from "../api/types";
import { ErrorBox } from "./bits";

/** The first sentence of "Where this key goes", ending before its full stop. */
export function keyKept(settings: SettingsView | null | undefined): string {
  if (!settings) return "The key is saved on this computer";
  const { keychain_name: name } = settings;
  if (settings.keys_in_keychain) return `The key is kept in ${name}, on this computer only`;
  // A keychain that does not open still has the keys: nothing of them is in the file.
  if (settings.keychain_problem) return `Saved keys are in ${name}, which could not be read (${settings.keychain_problem}). A key saved now waits as plain text in the settings file on this computer until it opens`;
  return `The key is saved as plain text in the settings file on this computer, because ${name} could not be used; it moves there when OpenChainTrail starts and can use it`;
}

/** A saved key on its closed row. Plain text is said there too: under "Where this key goes" alone it was missed. */
export function savedRow(end: string | null | undefined, plain: boolean): string {
  return `Saved${plain ? " as plain text" : ""}, ending in …${end}`;
}
/** Whether a key that can be read now lies in the settings file: also one saved while the keychain does not open (the keys
 * in it have their own line, "Could not be read"). */
export const plainKeys = (s: SettingsView | null | undefined): boolean => Boolean(s && !s.keys_in_keychain);

/** Saved keys that cannot be read now, and the way to them. */
export function KeychainLocked({ settings, onSaved }: { settings: SettingsView; onSaved: (v: SettingsView) => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  if (!settings.keychain_problem) return null;
  const open = async () => {
    setError(null);
    setBusy(true);
    try {
      onSaved(await call("settings_open_keychain", {}));
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="callout" role="alert" data-keychain-locked>
      <p style={{ margin: 0 }}>
        <strong>Your saved keys could not be read.</strong> They are in {settings.keychain_name}, but {settings.keychain_problem}. Nothing is lost. Unlock it, allow
        OpenChainTrail to use it if your system asks, and try again.
      </p>
      <div className="actions" style={{ marginTop: 8 }}>
        <button type="button" className="btn" onClick={() => void open()} disabled={busy}>
          {busy ? "Waiting for your system…" : "Try again"}
        </button>
      </div>
      <ErrorBox error={error} />
    </div>
  );
}
