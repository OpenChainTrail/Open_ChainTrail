import { describe, expect, it, vi } from "vitest";
import { invalidProps, showFieldError } from "./formError";

describe("form field errors", () => {
  it("marks only the field in error", () => {
    const err = { field: "txid", message: "Enter a transaction id" };
    expect(invalidProps(err, "txid", "trace-error")).toEqual({
      "aria-invalid": true,
      "aria-describedby": "trace-error",
    });
    expect(invalidProps(err, "to", "trace-error")).toEqual({});
    expect(invalidProps(null, "txid", "trace-error")).toEqual({});
    expect(invalidProps({ field: null, message: "Choose a direction" }, "txid", "trace-error")).toEqual({});
  });

  it("opens a folded section and focuses the matching input", () => {
    const details = { open: false } as HTMLDetailsElement;
    const focus = vi.fn();
    const input = {
      closest: vi.fn(() => details),
      focus,
    } as unknown as HTMLElement;
    const form = {
      querySelector: vi.fn(() => input),
    } as unknown as HTMLElement;

    showFieldError(form, { field: "maxHops", message: "Too low" });

    expect(form.querySelector).toHaveBeenCalledWith('[data-field="maxHops"]');
    expect(details.open).toBe(true);
    expect(focus).toHaveBeenCalledOnce();
  });

  it("does nothing when the form or error cannot name a field in the form", () => {
    const focus = vi.fn();
    const input = {
      closest: vi.fn(),
      focus,
    } as unknown as HTMLElement;
    const form = {
      querySelector: vi.fn(() => input),
    } as unknown as HTMLElement;

    showFieldError(null, { field: "txid", message: "x" });
    showFieldError(form, null);
    showFieldError(form, { field: null, message: "x" });

    form.querySelector = vi.fn(() => null);
    showFieldError(form, { field: "missing", message: "x" });

    expect(focus).not.toHaveBeenCalled();
  });
});
