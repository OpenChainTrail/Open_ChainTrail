import { describe, expect, it } from "vitest";
import type { SettingsView } from "../api/types";
import { plainKeys, savedRow } from "./Keychain";

const settings = (x: Partial<SettingsView>) => ({ keys_in_keychain: true, keychain_problem: null, ...x }) as SettingsView;

describe("a saved key's closed row", () => {
  it("says plain text where there is no keychain, and only there", () => {
    expect(savedRow("90", plainKeys(settings({ keys_in_keychain: false })))).toBe("Saved as plain text, ending in …90");
    expect(savedRow("90", plainKeys(settings({})))).toBe("Saved, ending in …90");
    // A key saved while the keychain does not open waits in the file.
    expect(plainKeys(settings({ keys_in_keychain: false, keychain_problem: "it is locked" }))).toBe(true);
    expect(plainKeys(null)).toBe(false);
  });
});
