// An address named by its keys (ADR-0132, ADR-0133), on its own page: one line marked as inferred
// with its level; what it rests on and the rule open in place. Under it the other addresses of the
// same key, which is arithmetic and no name.

import type { Chain, KeyNameView, SameKeyView, SwapVaultView } from "../api/types";
import { CHAIN_NAMES } from "../lib/assets";
import { keyNameWords } from "../lib/keyName";
import { claimRule, reasons, ruleById } from "../lib/rules";
import { href } from "../lib/route";
import { CategoryTag, Meter } from "./bits";
import { Why } from "./Why";

export function KeyNameNote({ found }: { found: KeyNameView }) {
  const w = keyNameWords(found);
  return (
    <section className="key-name" aria-label={w.title} style={{ display: "grid", gap: 4, padding: "8px 0" }}>
      <div className="lead-meta" style={{ color: "var(--ink)", fontSize: "var(--text-m)" }}>
        <strong>{w.title}</strong>
        <CategoryTag category={found.category} />
        <Meter confidence={found.confidence} />
        <span className="basis inference">Inferred</span>
      </div>
      <p className="small">{w.short}</p>
      <details className="fold">
        <summary>What this rests on, and what it means</summary>
        {w.more.map((p) => (
          <p key={p} className="small" style={{ overflowWrap: "anywhere" }}>
            {p}
          </p>
        ))}
        <Why reasons={reasons(ruleById(found.rule))} />
      </details>
    </section>
  );
}

/** A swap network's vault, told by the notes in its own payments (ADR-0148). */
export function VaultNote({ found }: { found: SwapVaultView }) {
  if (found.claim.kind !== "inference") return null;
  return (
    <section className="key-name" aria-label={found.title} style={{ display: "grid", gap: 4, padding: "8px 0" }}>
      <div className="lead-meta" style={{ color: "var(--ink)", fontSize: "var(--text-m)" }}>
        <strong>{found.title}</strong>
        <CategoryTag category="bridge" />
        <Meter confidence={found.claim.confidence} />
        <span className="basis inference">Inferred</span>
      </div>
      <p className="small">Its own payments carry the notes that THORChain, and networks built like it, write into every payment.</p>
      <details className="fold">
        <summary>What this rests on, and what it means</summary>
        {found.claim.evidence.map((e) => (
          <p key={e} className="small" style={{ overflowWrap: "anywhere" }}>
            {`${e.charAt(0).toUpperCase()}${e.slice(1)}.`}
          </p>
        ))}
        <p className="small">A vault pools what everybody pays in, so it belongs to no customer. Where a payment went is in the network's own record of the swap. This is a lead, not proof.</p>
        <Why reasons={reasons(claimRule(found.claim))} />
      </details>
    </section>
  );
}

/** The other addresses one private key makes. Nothing is asked of a chain until one is opened. */
export function SameKeyNote({ chain, found }: { chain: Chain; found: SameKeyView[] | undefined }) {
  if (!found?.length) return null;
  return (
    <details className="fold">
      <summary>{found.length === 1 ? `The same key's address on ${CHAIN_NAMES[found[0]!.chain]}` : `${found.length} other addresses of the same key`}</summary>
      <p className="small muted">
        One private key runs an address on every chain, so whoever can pay out of this one can pay out of {found.length === 1 ? "that one" : "those"}.
        {chain !== "bitcoin" && " An address that never sent anything can still turn out to be a contract, which has no key."}
      </p>
      {found.map((k) => (
        <p key={k.address} className="small" style={{ overflowWrap: "anywhere" }}>
          {CHAIN_NAMES[k.chain]}:{" "}
          <a className="mono" href={href(k.chain === "bitcoin" ? { page: "address", address: k.address } : { page: "aaddress", chain: k.chain, address: k.address })}>
            {k.address}
          </a>
        </p>
      ))}
    </details>
  );
}
