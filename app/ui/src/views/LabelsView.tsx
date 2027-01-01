import { type FormEvent, useEffect, useState } from "react";
import { call } from "../api/client";
import type { AddLabelRequest, Chain, EntityCategory, LabelView, OfacUpdateView } from "../api/types";
import { ErrorBox, useLoad } from "../components/bits";
import { OwnLabels } from "../components/OwnLabels";
import { WithdrawalSeed } from "../components/WithdrawalSeed";
import { CHAIN_NAMES } from "../lib/assets";
import { formatInt } from "../lib/format";
import { chainFor, chainsForAddress, needsChainChoice } from "../lib/labelChain";
import { useLabelUpdates } from "../components/LabelUpdate";
import { ADDRESS_LABELS, labelsOf } from "../lib/labelUpdate";
import { useAdvanced } from "../lib/level";
import { href } from "../lib/route";
import { CATEGORY_NAMES, CATEGORY_ORDER } from "../lib/meaning";
import { LabelList } from "./AddressView";

/** Which chain an address is on: asked only for a `0x` address (Ethereum or a rollup), since
 * labels are kept per chain and one hex address is often another party's on each. */
function ChainChoice({ address, chain, onChange, hint }: { address: string; chain: Chain; onChange: (c: Chain) => void; hint: string }) {
  if (!needsChainChoice(address)) return null;
  return (
    <label className="field">
      <span>Chain</span>
      <select value={chain} onChange={(e) => onChange(e.target.value as Chain)}>
        {chainsForAddress(address).map((c) => (
          <option key={c} value={c}>
            {CHAIN_NAMES[c]}
          </option>
        ))}
      </select>
      <span className="muted small">{hint}</span>
    </label>
  );
}

/** The choices of "How sure are you?". */
const HOW_SURE: [AddLabelRequest["confidence"], string, string][] = [
  ["high", "High", "Confirmed by the owner or an official record"],
  ["medium", "Medium", "Strong evidence"],
  ["low", "Low", "A hint only. Never stops a trace"],
];

/** `withdrawal`: the page was opened from the end of a trace to label an exchange from the person's own
 * withdrawal on that chain (ADR-0086); the form is shown with it chosen. */
export function LabelsView({
  address: initial,
  chain: initialChain,
  withdrawal,
}: {
  address?: string;
  chain?: Chain;
  withdrawal?: Chain;
}) {
  const [query, setQuery] = useState(initial ?? "");
  const [queryChain, setQueryChain] = useState<Chain | undefined>(initialChain);
  const [looked, setLooked] = useState<{ address: string; chain: Chain; labels: LabelView[] } | null>(null);
  const [lookupError, setLookupError] = useState<unknown>(null);
  const status = useLoad(() => call("status", {}), []).data;
  const advanced = useAdvanced();
  const updates = useLabelUpdates().view;
  const lookup = async (a: string, c: Chain) => {
    setLookupError(null);
    try {
      setLooked({ address: a, chain: c, labels: await call("label_lookup", { address: a, chain: c }) });
    } catch (e) {
      setLooked(null);
      setLookupError(e);
    }
  };
  useEffect(() => {
    if (initial) void lookup(initial, chainFor(initial, initialChain));
  }, [initial, initialChain]);

  // No defaults for category and confidence: a service label at Medium or High stops every
  // later trace at that address, so it must be a choice, not a slip.
  const [form, setForm] = useState<
    Omit<AddLabelRequest, "category" | "confidence"> & {
      category: AddLabelRequest["category"] | "";
      confidence: AddLabelRequest["confidence"] | "";
    }
  >({
    address: initial ?? "",
    chain: initial ? chainFor(initial, initialChain) : null,
    entity: "",
    category: "",
    confidence: "",
    note: "",
    source: "",
  });
  const [added, setAdded] = useState<string | null>(null);
  const [addError, setAddError] = useState<unknown>(null);
  const add = async (e: FormEvent) => {
    e.preventDefault();
    setAddError(null);
    setAdded(null);
    if (!form.category || !form.confidence) {
      setAddError(new Error("Choose what it is and how sure you are."));
      return;
    }
    const chain = chainFor(form.address, form.chain);
    try {
      const labels = await call("label_add", {
        ...form,
        chain,
        category: form.category,
        confidence: form.confidence,
        note: form.note?.trim() || null,
        source: form.source?.trim() || null,
      });
      setAdded(`Saved. ${form.address} on ${CHAIN_NAMES[chain]} now has ${labels.length} label${labels.length === 1 ? "" : "s"}.`);
      if (looked?.address === form.address && looked.chain === chain) setLooked({ address: form.address, chain, labels });
    } catch (err) {
      setAddError(err);
    }
  };

  const [ofac, setOfac] = useState<OfacUpdateView | null>(null);
  const [ofacBusy, setOfacBusy] = useState(false);
  const [ofacError, setOfacError] = useState<unknown>(null);
  const updateOfac = async () => {
    setOfacBusy(true);
    setOfacError(null);
    try {
      setOfac(await call("update_ofac", {}));
    } catch (e) {
      setOfacError(e);
    } finally {
      setOfacBusy(false);
    }
  };

  return (
    <div className="page">
      <div className="page-inner labels-page">
        <section className="whose" aria-labelledby="whose">
          <h1 id="whose">Whose address is it?</h1>
          <form
            className="whose-box"
            onSubmit={(e) => {
              e.preventDefault();
              if (query.trim()) void lookup(query.trim(), chainFor(query, queryChain));
            }}
          >
            <input aria-label="Address to look up" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Bitcoin, Ethereum or Tron address" spellCheck={false} />
            <button className="btn primary" type="submit">
              Look up
            </button>
          </form>
          <ChainChoice
            address={query}
            chain={chainFor(query, queryChain)}
            onChange={setQueryChain}
            hint="The same 0x address can belong to someone else on each chain."
          />
          <p className="muted">
            A label is a lead, not proof. {updates && labelsOf(updates)}{" "}
            {advanced && status && `${formatInt(status.labelled_addresses)} labelled addresses. `}
            <a href={href({ page: "settings", section: ADDRESS_LABELS })}>Get newer labels</a>
          </p>
          <ErrorBox error={lookupError} />
          {looked && (
            <div className="panel whose-answer">
              <p className="mono small">
                {looked.address} <span className="muted">on {CHAIN_NAMES[looked.chain]}</span>
              </p>
              <LabelList labels={looked.labels} address={looked.address} />
              <OwnLabels
                key={`${looked.chain}:${looked.address}`}
                address={looked.address}
                chain={looked.chain}
                labels={looked.labels}
                onChange={(labels) => setLooked({ ...looked, labels })}
              />
            </div>
          )}
        </section>

        <div className="labels-columns">
          <section aria-labelledby="add-label">
            <h2 id="add-label">Add your own label</h2>
            <form onSubmit={add} className="label-form">
              <div className="form-grid">
                <label className="field" style={{ gridColumn: "1 / -1" }}>
                  <span>Address</span>
                  <input className="mono" value={form.address} onChange={(e) => setForm({ ...form, address: e.target.value })} spellCheck={false} required />
                </label>
                <ChainChoice
                  address={form.address}
                  chain={chainFor(form.address, form.chain)}
                  onChange={(c) => setForm({ ...form, chain: c })}
                  hint="The label is kept for this chain only."
                />
                <label className="field">
                  <span>Who owns it</span>
                  <input value={form.entity} onChange={(e) => setForm({ ...form, entity: e.target.value })} placeholder="Example Exchange" required />
                </label>
                <label className="field">
                  <span>What it is</span>
                  <select
                    required
                    value={form.category}
                    onChange={(e) => setForm({ ...form, category: e.target.value as EntityCategory })}
                  >
                    <option value="" disabled>
                      Exchange, mixer, scam…
                    </option>
                    {CATEGORY_ORDER.map((c) => (
                      <option key={c} value={c}>
                        {CATEGORY_NAMES[c]}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
              <fieldset className="how-sure">
                <legend>How sure are you?</legend>
                {HOW_SURE.map(([value, name, what]) => (
                  <label key={value} className={form.confidence === value ? "chosen" : undefined}>
                    <input type="radio" name="confidence" value={value} required checked={form.confidence === value} onChange={() => setForm({ ...form, confidence: value })} />
                    <strong>{name}</strong>
                    <span className="small muted">{what}</span>
                  </label>
                ))}
              </fieldset>
              <p className="small muted">A service, such as an exchange or a mixer, at Medium or High stops every later trace at this address.</p>
              <details className="fold">
                <summary>Add a link or a note</summary>
                <div className="form-grid">
                  <label className="field">
                    <span>Link or reference</span>
                    <input value={form.source ?? ""} onChange={(e) => setForm({ ...form, source: e.target.value })} />
                  </label>
                  <label className="field">
                    <span>Note</span>
                    <input value={form.note ?? ""} onChange={(e) => setForm({ ...form, note: e.target.value })} />
                  </label>
                </div>
              </details>
              <div className="actions">
                <button className="btn primary" type="submit">
                  Save label
                </button>
                <span className="muted">Kept on this computer only.</span>
              </div>
              {added && (
                <p className="small" role="status">
                  {added}
                </p>
              )}
              <ErrorBox error={addError} />
            </form>
          </section>

          <div className="labels-aside">
            <WithdrawalSeed chain={withdrawal} />

            <section>
              <h2>US sanctions list</h2>
              <p>
                <button className="linklike" type="button" onClick={updateOfac} disabled={ofacBusy}>
                  {ofacBusy ? "Updating…" : "Get the newest list now"}
                </button>
              </p>
              {ofac && (
                <p className="small" role="status">
                  Updated: {formatInt(ofac.addresses)} addresses from {ofac.entries} sanctioned entries, list dated {ofac.as_of}.
                </p>
              )}
              <ErrorBox error={ofacError} />
            </section>

            <section>
              <h2>A label is wrong?</h2>
              <p>Open the address and report it there.</p>
            </section>
          </div>
        </div>
        <p className="small muted">Licences and credits are in the file THIRD_PARTY_NOTICES.md that comes with the app.</p>
      </div>
    </div>
  );
}
