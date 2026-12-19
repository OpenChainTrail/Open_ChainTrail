import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { ErrorBoundary } from "./ErrorBoundary";

it("shows the error and a reload in place of a part that failed to draw (audit UI-6)", () => {
  const b = new ErrorBoundary({ children: <p>fine</p>, reset: "#/cases" });
  expect(renderToStaticMarkup(<>{b.render()}</>)).toBe("<p>fine</p>");
  b.state = { ...b.state, ...ErrorBoundary.getDerivedStateFromError(new Error("chunk failed to load")) };
  const html = renderToStaticMarkup(<>{b.render()}</>);
  expect(html).toContain("This part of the page could not be shown.");
  expect(html).toContain('role="alert"');
  expect(html).toContain("Reload");
  // The program's own words are kept, folded, for a bug report (review 5, security m4).
  expect(html).toMatch(/<details class="fold"><summary>What the program said \(for a bug report\)<\/summary><p class="small">chunk failed to load<\/p><\/details>/);
  // The same page keeps the error (a merged update, as React makes it); another page draws again.
  expect(ErrorBoundary.getDerivedStateFromProps({ children: null, reset: "#/cases" }, b.state)).toBeNull();
  expect(ErrorBoundary.getDerivedStateFromProps({ children: null, reset: "#/" }, b.state)).toEqual({ error: null, reset: "#/" });
});

it("says what failed in the part's own words, with its ways on", () => {
  const b = new ErrorBoundary({
    children: <p>fine</p>,
    what: "This saved trace cannot be shown.",
    after: <a href="#/case/c1">Back to the case</a>,
  });
  b.state = { ...b.state, ...ErrorBoundary.getDerivedStateFromError(new TypeError("Cannot read properties of undefined (reading 'id')")) };
  const html = renderToStaticMarkup(<>{b.render()}</>);
  expect(html).toContain("This saved trace cannot be shown.");
  expect(html).not.toContain("This part of the page");
  expect(html).toContain('<a href="#/case/c1">Back to the case</a>');
  // The program's words only in the fold, never in the sentence.
  expect(html.indexOf("Cannot read properties")).toBeGreaterThan(html.indexOf("<details"));
});
