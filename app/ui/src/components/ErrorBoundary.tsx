// A part of the page that failed to draw (or whose code failed to load) shows its error in
// place, instead of blanking the window: the top bar and the running-work strip stay usable.
// The page says in plain words what failed and what to do; the program's own message, which
// means nothing to most readers, is folded away for a bug report (review 5, security m4).

import { Component, type ReactNode } from "react";

interface Props {
  children: ReactNode;
  /** When it changes (another page), the part is drawn again. */
  reset?: string;
  /** What failed, in plain words, for a part that knows (a saved trace); a general sentence otherwise. */
  what?: ReactNode;
  /** Ways on from here (back to the case, run again), under the sentence. */
  after?: ReactNode;
}

/** The program's own message of an error, for the fold. */
export function errorDetail(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export class ErrorBoundary extends Component<Props, { error: unknown }> {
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
        <div className="error" role="alert">
          {this.props.what ?? "This part of the page could not be shown."}{" "}
          <button type="button" className="linklike" onClick={() => window.location.reload()}>
            Reload
          </button>
        </div>
        {this.props.after}
        <details className="fold">
          <summary>What the program said (for a bug report)</summary>
          <p className="small">{errorDetail(this.state.error)}</p>
        </details>
      </div>
    );
  }
}
