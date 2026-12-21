import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { neighbourControl } from "./focus";

class MockElement {
  nextElementSibling: MockElement | null = null;
  previousElementSibling: MockElement | null = null;
  selector: string | null = null;
  descendant: MockHTMLElement | null = null;

  matches(selector: string): boolean {
    return this.selector === selector;
  }

  querySelector(selector: string): MockHTMLElement | null {
    return this.descendant?.matches(selector) ? this.descendant : null;
  }
}

class MockHTMLElement extends MockElement {}

describe("neighbourControl", () => {
  beforeEach(() => vi.stubGlobal("HTMLElement", MockHTMLElement));
  afterEach(() => vi.unstubAllGlobals());

  function control(): MockHTMLElement {
    const c = new MockHTMLElement();
    c.selector = "button, a[href], [tabindex]";
    return c;
  }

  function row(selector: string | null = null, descendant: MockHTMLElement | null = null): MockHTMLElement {
    const el = new MockHTMLElement();
    el.selector = selector;
    el.descendant = descendant;
    return el;
  }

  it("returns the next sibling itself when it matches, or its first matching descendant", () => {
    const el = row();
    const nextSelf = row("button, a[href], [tabindex]");
    el.nextElementSibling = nextSelf;
    expect(neighbourControl(el as unknown as Element)).toBe(nextSelf);

    const descendant = control();
    const nextWithDescendant = row(null, descendant);
    el.nextElementSibling = nextWithDescendant;
    expect(neighbourControl(el as unknown as Element)).toBe(descendant);
  });

  it("uses the previous sibling when there is no next sibling or the next holds no control", () => {
    const previous = control();
    const el = row();
    el.previousElementSibling = previous;
    expect(neighbourControl(el as unknown as Element)).toBe(previous);

    el.nextElementSibling = row();
    expect(neighbourControl(el as unknown as Element)).toBe(previous);
  });

  it("returns null for an only child, null, and undefined", () => {
    expect(neighbourControl(row() as unknown as Element)).toBeNull();
    expect(neighbourControl(null)).toBeNull();
    expect(neighbourControl(undefined)).toBeNull();
  });

  it("honours a custom selector", () => {
    const el = row();
    const next = row("a[href]");
    el.nextElementSibling = next;
    expect(neighbourControl(el as unknown as Element, "a[href]")).toBe(next);
  });
});
