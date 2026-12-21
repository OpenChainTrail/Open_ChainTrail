import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "../api/client";
import { KEY_NAMES, isKeyRequired, keysChanged, onKeysChanged } from "./keys";

describe("API key helpers", () => {
  beforeEach(() => {
    const listeners = new Map<string, Set<(event: Event) => void>>();
    vi.stubGlobal(
      "CustomEvent",
      class {
        type: string;
        detail: unknown;
        constructor(type: string, init?: CustomEventInit) {
          this.type = type;
          this.detail = init?.detail;
        }
      },
    );
    vi.stubGlobal("window", {
      addEventListener(type: string, listener: (event: Event) => void) {
        const set = listeners.get(type) ?? new Set();
        set.add(listener);
        listeners.set(type, set);
      },
      removeEventListener(type: string, listener: (event: Event) => void) {
        listeners.get(type)?.delete(listener);
      },
      dispatchEvent(event: Event) {
        for (const listener of listeners.get(event.type) ?? []) listener(event);
        return true;
      },
    });
  });

  afterEach(() => vi.unstubAllGlobals());

  it("recognizes only key_required API errors", () => {
    expect(isKeyRequired(new ApiError({ kind: "key_required", message: "Key required" }))).toBe(true);
    expect(isKeyRequired(new ApiError({ kind: "unavailable", message: "Unavailable" }))).toBe(false);
    expect(isKeyRequired(new Error("Key required"))).toBe(false);
    expect(isKeyRequired("Key required")).toBe(false);
    expect(isKeyRequired(null)).toBe(false);
  });

  it("tells listeners which key changed", () => {
    const first = vi.fn();
    const second = vi.fn();
    const stopFirst = onKeysChanged(first);
    const stopSecond = onKeysChanged(second);

    keysChanged("alchemy");

    expect(first).toHaveBeenCalledWith("alchemy");
    expect(second).toHaveBeenCalledWith("alchemy");

    stopFirst();
    stopSecond();
  });

  it("stops a listener after its stop function is called", () => {
    const listener = vi.fn();
    const stop = onKeysChanged(listener);

    stop();
    keysChanged("infura");

    expect(listener).not.toHaveBeenCalled();
  });

  it("names both needed keys", () => {
    expect(KEY_NAMES).toEqual({ alchemy: "Alchemy", infura: "Infura" });
  });
});
