import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import type { SettingsView } from "../api/types";
import { KeychainLocked, keyKept } from "./Keychain";

const settings = (more: Partial<SettingsView>) => ({ keychain_name: "the macOS Keychain", keys_in_keychain: true, ...more }) as SettingsView;
const shown = (s: SettingsView) => renderToStaticMarkup(<KeychainLocked settings={s} onSaved={() => undefined} />);

it("says where a key is kept, and plain text wherever it is plain text", () => {
  expect(keyKept(settings({}))).toBe("The key is kept in the macOS Keychain, on this computer only");
  expect(keyKept(settings({ keys_in_keychain: false }))).toMatch(/plain text in the settings file.*because the macOS Keychain could not be used/);
  // Locked: the saved keys are not in the file.
  const locked = keyKept(settings({ keys_in_keychain: false, keychain_problem: "it did not open: it is locked" }));
  expect(locked).toMatch(/^Saved keys are in the macOS Keychain, which could not be read/);
  expect(locked).not.toContain("The key is saved as plain text");
  // Not read yet: nothing is claimed.
  expect(keyKept(null)).not.toMatch(/Keychain|plain text/);
});

it("says saved keys that cannot be read are not lost, and offers to try again", () => {
  expect(shown(settings({}))).toBe("");
  const html = shown(settings({ keys_in_keychain: false, keychain_problem: "it did not open: it is locked" }));
  expect(html).toContain("could not be read");
  expect(html).toContain("Nothing is lost");
  expect(html).toContain("Try again");
});
