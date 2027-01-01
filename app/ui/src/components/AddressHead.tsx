// The head of an address's page (ADR-0201): whose it is, as the label data has it, how sure that is, the
// address itself, and what can be done from here. Without a label the address is the heading.

import type { ReactNode } from "react";
import type { LabelView } from "../api/types";
import { type LabelGroup, basisTag, groupLabels, labelStatement, reportLabelHref } from "../lib/labelBasis";
import { categoryName } from "../lib/meaning";
import { CategoryTag, CopyButton, KindIcon, LinkedCompanies, Meter, labelColour, labelKind } from "./bits";

export const NO_LABELS = "No labels for this address. That means unknown, not innocent.";

export function AddressHead({ what, address, labels, actions, children }: { /** "Bitcoin address". */ what: string; address: string; /** Null while they are read, or where something else says whose it is. */ labels: readonly LabelView[] | null; actions: ReactNode; /** More on whose it is, under it. */ children?: ReactNode }) {
  const groups = labels ? groupLabels([...labels]) : [];
  const first = groups[0];
  const l = first?.head;
  return (
    <header className="address-head">
      {l && (
        <span className="big-kind">
          <KindIcon category={l.category} colour={labelColour(l.category)} />
        </span>
      )}
      <div className="address-who">
        {l ? (
          <>
            <h1>{l.entity}</h1>
            <div className="lead-meta">
              <span>{labelKind(l.category) ?? categoryName(l.category)}</span>
              <span className="basis attribution">{basisTag(l)}</span>
              <Meter confidence={l.confidence} />
            </div>
          </>
        ) : null}
        <div className="page-id">
          {l ? <p className="mono">{address}</p> : <h1 className="mono">{address}</h1>}
          <CopyButton text={address} />
          <span className="muted">{what}</span>
        </div>
        {first && <LabelMoreOf g={first} address={address} />}
        {labels?.length === 0 && <p className="muted">{NO_LABELS}</p>}
        {groups.length > 1 && (
          <section aria-label="Other labels">
            <LabelGroups groups={groups.slice(1)} address={address} />
          </section>
        )}
        {children}
      </div>
      <div className="address-acts">{actions}</div>
    </header>
  );
}

export function LabelGroups({ groups, address }: { groups: readonly LabelGroup[]; address?: string }) {
  return (
    <ul className="leads">
      {groups.map((g) => {
        const l = g.head;
        return (
          <li key={`${l.pack}|${l.entity}|${l.category}|${l.confidence}`} style={{ display: "grid", gap: 4, padding: "8px 0" }}>
            <div className="lead-meta" style={{ color: "var(--ink)", fontSize: "var(--text-m)" }}>
              <strong>{l.entity}</strong>
              <CategoryTag category={l.category} words={labelKind(l.category)} />
              <Meter confidence={l.confidence} />
              <span className="basis attribution">{basisTag(l)}</span>
            </div>
            <LabelMoreOf g={g} address={address} />
          </li>
        );
      })}
    </ul>
  );
}

/** Its cautions, in sight, and the rest of what its labels say, which opens in place (ADR-0055). */
function LabelMoreOf({ g, address }: { g: LabelGroup; address?: string }) {
  return (
    <>
      {g.cautions.map((c) => (
        <p key={c} className="small label-caution" role="note">
          <span className="basis caution">Caution</span> {c}
        </p>
      ))}
      <details className="fold">
        <summary>More about this label</summary>
        {g.labels.length > 1 ? (
          <ul className="label-source-list">
            {g.labels.map((x, i) => (
              <li key={i}>
                <LabelMore l={x} address={i === 0 ? address : undefined} />
              </li>
            ))}
          </ul>
        ) : (
          <LabelMore l={g.head} address={address} />
        )}
      </details>
    </>
  );
}

/** What one label says of the address, and where to say that it is wrong. */
function LabelMore({ l, address }: { l: LabelView; address?: string }) {
  return (
    <>
      <p className="small">{labelStatement(l)}</p>
      <LinkedCompanies links={l.links} />
      {l.note && <p className="small">{l.note}</p>}
      {address && l.basis !== "user" && (
        <p className="small muted">
          <a href={reportLabelHref(l, address)} target="_blank" rel="noreferrer noopener">
            Report this label as wrong
          </a>{" "}
          (opens an issue form on github.com: the link tells GitHub this address, and the issue is public
          under your GitHub account once you send it)
        </p>
      )}
    </>
  );
}
