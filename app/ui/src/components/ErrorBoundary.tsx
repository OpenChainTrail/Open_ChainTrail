// A part of the page that failed to draw (or whose code failed to load) shows its error in
// place, instead of blanking the window: the top bar and the running-work strip stay usable.

import { Component, type ReactNode } from "react";
import { ErrorBox } from "./bits";

/** `reset`: when it changes (another page), the part is drawn again. */
export class ErrorBoundary extends Component<{ children: ReactNode; reset?: string }, { error: unknown }> {
  state: { error: unknown } = { error: null };

  static getDerivedStateFromError(error: unknown): { error: unknown } {
    return { error: error ?? new Error("unknown error") };
  }

  componentDidUpdate(prev: { reset?: string }): void {
    if (this.state.error && prev.reset !== this.props.reset) this.setState({ error: null });
  }

  render(): ReactNode {
    if (!this.state.error) return this.props.children;
    return (
      <div className="page-inner">
        <ErrorBox error={this.state.error} />
        <p>
          This part of the page could not be shown.{" "}
          <button type="button" className="linklike" onClick={() => window.location.reload()}>
            Reload
          </button>
        </p>
      </div>
    );
  }
}
