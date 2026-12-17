import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { ErrorBoundary } from "./ErrorBoundary";

it("shows the error and a reload in place of a part that failed to draw (audit UI-6)", () => {
  const b = new ErrorBoundary({ children: <p>fine</p>, reset: "#/cases" });
  expect(renderToStaticMarkup(<>{b.render()}</>)).toBe("<p>fine</p>");
  b.state = ErrorBoundary.getDerivedStateFromError(new Error("chunk failed to load"));
  const html = renderToStaticMarkup(<>{b.render()}</>);
  expect(html).toContain("chunk failed to load");
  expect(html).toContain('role="alert"');
  expect(html).toContain("Reload");
  // Another page draws again.
  let next: unknown = "kept";
  b.setState = ((s: { error: unknown }) => (next = s.error)) as typeof b.setState;
  b.componentDidUpdate({ reset: "#/" });
  expect(next).toBeNull();
});
