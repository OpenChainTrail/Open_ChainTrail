// The search (ADR-0036 stage 3): in the top bar, and on the start page as its one big box in
// place of the top bar's (before: two boxes there did the same thing). Ctrl+K (⌘K) goes to it from anywhere. An address
// or transaction id is looked up on its chain, as before; any text of two characters or more
// is also searched for in the cases on this computer, and each match names its case, where
// in the case it is, and its chain. Arrow keys move through the matches, Enter opens one,
// Escape closes the list.

import { type FormEvent, type KeyboardEvent, type MouseEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import { call } from "../api/client";
import { ErrorBox } from "./bits";
import { LookingUp } from "./LookingUp";
import type { CaseSearchView, SearchHit } from "../api/types";
import { CHAIN_NAMES } from "../lib/assets";
import { isKeyRequired } from "../lib/keys";
import { shortId } from "../lib/format";
import { go } from "../lib/route";
import { FIELD_NAMES, MIN_SEARCH, groupHits, hitRoute, lookupId } from "../lib/search";

/** Matches listed at most; the service says when there were more. */
const LIST = 30;
/** Wait after typing before searching the cases (ms). */
const PAUSE = 180;

type Option = { kind: "lookup"; id: string } | { kind: "hit"; hit: SearchHit };

const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);

/** Said beside the big box when it is pressed with nothing in it. */
export const EMPTY_LOOKUP = "Paste a transaction id or an address first.";

export function Search({
  onLookup,
  hero = false,
  error = null,
  onRetry,
  page = "",
  looking = null,
  onStop = () => {},
  children,
}: {
  onLookup: (query: string) => void;
  hero?: boolean;
  error?: unknown;
  /** Looks the same up again after `error`. */
  onRetry?: () => void;
  /** The page on screen (its address): on another page the box empties, unless it is being typed in. */
  page?: string;
  /** What is being looked up from this box now; the big box says so under itself. */
  looking?: string | null;
  onStop?: () => void;
  /** Stands right under the big box, above its suggestions. */
  children?: ReactNode;
}) {
  const [query, setQuery] = useState("");
  const [empty, setEmpty] = useState(false);
  const [open, setOpen] = useState(false);
  // In a narrow window (or at 200 % zoom) the box is a button until pressed: it
  // then takes a line of its own under the bar. In a wide window this changes nothing.
  const [expanded, setExpanded] = useState(false);
  const focusOnOpen = useRef(false);
  const [active, setActive] = useState(0);
  const [found, setFound] = useState<{ q: string; view: CaseSearchView | null; error: string | null } | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const listId = useId();

  // Ctrl+K / ⌘K: to the search box from anywhere, its text selected.
  useEffect(() => {
    const onKey = (e: globalThis.KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        focusOnOpen.current = true;
        setExpanded(true);
        input.current?.focus();
        input.current?.select();
        setOpen(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // Opened by its button: the focus goes into the box once it is shown.
  useEffect(() => {
    if (!expanded || !focusOnOpen.current) return;
    focusOnOpen.current = false;
    input.current?.focus();
    input.current?.select();
  }, [expanded]);

  // Another page: the last look-up's text goes, unless the box has the focus (someone is typing,
  // or the look-up just led here and the page shows what it names):
  // an address never stays in the box while a different trace is on screen.
  useEffect(() => {
    if (document.activeElement === input.current) return;
    setQuery("");
    setEmpty(false);
    setOpen(false);
  }, [page]);

  // The cases, searched once typing pauses.
  const q = query.trim();
  useEffect(() => {
    if (q.length < MIN_SEARCH) return;
    let live = true;
    const timer = window.setTimeout(() => {
      call("case_search", { query: q, limit: LIST }).then(
        (view) => live && setFound({ q, view, error: null }),
        (e: unknown) => live && setFound({ q, view: null, error: e instanceof Error ? e.message : String(e) }),
      );
    }, PAUSE);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [q]);

  const id = lookupId(q);
  const current = found && found.q === q ? found : null;
  const options: Option[] = [
    ...(id ? [{ kind: "lookup" as const, id }] : []),
    ...(current?.view?.hits ?? []).map((hit) => ({ kind: "hit" as const, hit })),
  ];
  const shown = open && q.length >= MIN_SEARCH;
  const at = Math.min(active, Math.max(options.length - 1, 0));

  const choose = (o: Option | undefined) => {
    setOpen(false);
    if (!o) return onLookup(q);
    if (o.kind === "lookup") return onLookup(o.id);
    go(hitRoute(o.hit));
  };
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!q) {
      // Said beside the box, which keeps the focus (before: an empty "Look it up" did nothing).
      // Not under the notice that a recovery phrase was just taken out of the box.
      setEmpty(document.querySelector("[data-secret-warning]") === null);
      input.current?.focus();
      return;
    }
    // Enter: the highlighted match; with none listed (yet), a look-up as before.
    choose(shown ? options[at] : undefined);
  };
  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      setOpen(true);
      if (options.length > 0) setActive((at + (e.key === "ArrowDown" ? 1 : options.length - 1)) % options.length);
    } else if (e.key === "Escape") {
      if (open) e.preventDefault();
      setOpen(false);
      if (!shown && !query) setExpanded(false);
    }
  };
  const optionId = (i: number) => `${listId}-o${i}`;

  let n = 0;
  const optionProps = (i: number) => ({
    id: optionId(i),
    role: "option" as const,
    "aria-selected": i === at,
    className: `search-option${i === at ? " active" : ""}`,
    // Keeps the focus in the box (a click is not a blur).
    onMouseDown: (e: MouseEvent) => e.preventDefault(),
    // Only a pointer that moves picks an option: the list appearing under a resting pointer
    // (the browser then reports a move of 0) must not change what Enter opens.
    onMouseMove: (e: MouseEvent) => (e.movementX !== 0 || e.movementY !== 0) && setActive(i),
    onClick: () => choose(options[i]),
  });

  // The big box's messages are tied to it: nothing typed, or the look-up's error
  // under the box (a key it needs is set up there instead, which is no error of the box's).
  const errorId = `${listId}-error`;
  const failed = hero && !!error && !isKeyRequired(error);
  const described = [hero && empty ? `${listId}-empty` : null, failed ? errorId : null].filter(Boolean).join(" ") || undefined;
  const box = (
    <div
      className={`search-box${expanded ? " expanded" : ""}`}
      onBlur={
        hero
          ? undefined
          : (e) => {
              // Left empty, the box folds back to its button (in a narrow window).
              if (!query && !e.currentTarget.contains(e.relatedTarget as Node | null)) setExpanded(false);
            }
      }
    >
      {/* The start page's big box is always open; the top bar's is a button in a narrow window. */}
      {!hero && (
        <button
          type="button"
          className="btn subtle search-open"
          aria-expanded={expanded}
          onClick={() => {
            focusOnOpen.current = true;
            setExpanded((x) => !x);
          }}
        >
          <Magnifier />
          Search
        </button>
      )}
      <form className={hero ? "search hero-search" : "search"} onSubmit={submit} role="search" aria-label="Addresses, transactions and cases">
        <input
          ref={input}
          id={hero ? "hero-search" : undefined}
          aria-label="Search"
          role="combobox"
          aria-expanded={shown && options.length > 0}
          aria-controls={shown ? listId : undefined}
          aria-autocomplete="list"
          aria-activedescendant={shown && options.length > 0 ? optionId(at) : undefined}
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setEmpty(false);
            setActive(0);
            setOpen(true);
          }}
          onFocus={() => setOpen(true)}
          onBlur={() => setOpen(false)}
          onKeyDown={onKeyDown}
          placeholder={hero ? "Transaction id or address" : "Address, transaction or case"}
          aria-invalid={failed ? true : undefined}
          aria-describedby={described}
          spellCheck={false}
          autoComplete="off"
        />
        {/* Not `disabled`: that would drop the keyboard's focus. A second press asks nothing. */}
        {hero ? (
          <button className={looking ? "btn primary busy" : "btn primary"} type="submit" aria-disabled={looking ? true : undefined}>
            {looking ? "Looking…" : "Look it up"}
          </button>
        ) : (
          <>
            <kbd aria-hidden="true">{isMac ? "⌘K" : "Ctrl+K"}</kbd>
            {/* Drawn before the text (styles): the magnifier is the button. */}
            <button className="search-go" type="submit" aria-disabled={looking ? true : undefined} aria-label={looking ? "Looking…" : "Look up"} title="Look up">
              <Magnifier />
            </button>
          </>
        )}
      </form>
      {/* Right under what was typed, before anything else that stands there. */}
      {hero && !!error && <ErrorBox error={error} id={errorId} onRetry={onRetry} />}
      {children}
      {shown && (
        <div className="search-results">
          <ul id={listId} role="listbox" aria-label="Search results">
            {id && (
              <li {...optionProps(n++)}>
                Look up <span className="mono">{shortId(id, 12, 8)}</span> on its chain
              </li>
            )}
            {groupHits(current?.view?.hits ?? []).map((g) => (
              <li key={g.caseId} role="presentation">
                <div className="search-group" role="presentation">
                  Case: <strong>{g.caseTitle}</strong>
                </div>
                <ul role="group" aria-label={`Case: ${g.caseTitle}`}>
                  {g.hits.map((h) => (
                    <li key={`${h.field}|${h.place}|${n}`} {...optionProps(n++)}>
                      <HitText hit={h} />
                    </li>
                  ))}
                </ul>
              </li>
            ))}
          </ul>
          <SearchNote q={q} current={current} hasLookup={!!id} />
        </div>
      )}
    </div>
  );
  if (!hero) return box;
  // The big box says beside itself what went wrong: nothing typed, or what the look-up found.
  return (
    <div className="search-hero">
      {box}
      {empty && (
        <p id={`${listId}-empty`} className="search-hero-note" role="status">
          {EMPTY_LOOKUP}
        </p>
      )}
      {looking && <LookingUp key={looking} query={looking} onStop={onStop} />}
    </div>
  );
}

function Magnifier() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
      <circle cx="6.5" cy="6.5" r="4.5" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M10 10 14.5 14.5" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  );
}

function HitText({ hit: h }: { hit: SearchHit }) {
  const field = FIELD_NAMES[h.field];
  return (
    <>
      <span className="search-place">
        {h.place}
        {field && <span className="muted">, {field}</span>}
        {h.chain && <span className="muted"> · {CHAIN_NAMES[h.chain]}</span>}
      </span>
      {h.field !== "trace_data" && (
        <span className="search-snippet">
          {h.before}
          <mark>{h.matched}</mark>
          {h.after}
        </span>
      )}
    </>
  );
}

function SearchNote({
  q,
  current,
  hasLookup,
}: {
  q: string;
  current: { view: CaseSearchView | null; error: string | null } | null;
  hasLookup: boolean;
}) {
  let text: string;
  if (!current) text = "Searching your cases…";
  else if (current.error) text = `Your cases could not be searched: ${current.error}`;
  else {
    const v = current.view!;
    const where = `${v.cases} case${v.cases === 1 ? "" : "s"} on this computer`;
    text =
      v.hits.length === 0
        ? `Not found in ${where}${hasLookup ? "" : `: “${q}”`}.`
        : v.truncated
          ? `The first ${v.hits.length} matches in ${where}; type more to narrow them.`
          : `${v.hits.length} match${v.hits.length === 1 ? "" : "es"} in ${where}${v.searched_trace_data ? ", saved traces' data included" : ""}.`;
    if (v.problems.length > 0) text += ` ${v.problems.length} could not be read and were not searched.`;
  }
  return (
    <p className="search-note small muted" role="status">
      {text}
    </p>
  );
}
