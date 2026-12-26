import { type FormEvent, useEffect, useState } from "react";
import { call } from "../api/client";
import type { AddLabelRequest, Chain, EntityCategory, LabelView, OfacUpdateView } from "../api/types";
import { ErrorBox, Loading, useLoad } from "../components/bits";
import { Why } from "../components/Why";
import { OwnLabels } from "../components/OwnLabels";
import { WithdrawalSeed } from "../components/WithdrawalSeed";
import { CHAIN_NAMES } from "../lib/assets";
import { formatInt } from "../lib/format";
import { chainFor, chainsForAddress, needsChainChoice } from "../lib/labelChain";
import { useLabelUpdates } from "../components/LabelUpdate";
import { ADDRESS_LABELS, inUseText } from "../lib/labelUpdate";
import { href } from "../lib/route";
import { CATEGORY_NAMES, CATEGORY_ORDER } from "../lib/meaning";
import { reasons, ruleById } from "../lib/rules";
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
  const packs = useLoad(() => call("label_packs", {}), []);
  const updates = useLabelUpdates().view;
  const [packQuery, setPackQuery] = useState("");
  const packWords = packQuery.toLowerCase().split(/\s+/).filter(Boolean);
  const shownPacks = (packs.data ?? []).filter((p) => {
    const text = `${p.title} ${p.id} ${p.licence} ${p.source} ${p.as_of ?? ""}`.toLowerCase();
    return packWords.every((w) => text.includes(w));
  });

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
      setAddError(new Error("Choose a category and how sure you are."));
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
      <div className="page-inner">
        <header style={{ display: "grid", gap: 8 }}>
          <h1>Labels</h1>
          <p className="muted" style={{ maxWidth: "70ch" }}>
            Labels say who owns an address and where that claim comes from. Every label links to its source; none
            is treated as proof.
          </p>
          {updates && (
            <p className="small">
              {inUseText(updates)} <a href={href({ page: "settings", section: ADDRESS_LABELS })}>Address labels in Settings</a>
            </p>
          )}
        </header>

        <section className="panel" style={{ display: "grid", gap: 12 }}>
          <h2>Look up an address</h2>
          <form
            className="search"
            style={{ maxWidth: "none" }}
            onSubmit={(e) => {
              e.preventDefault();
              if (query.trim()) void lookup(query.trim(), chainFor(query, queryChain));
            }}
          >
            <input aria-label="Address to look up" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Bitcoin, Ethereum, rollup or Tron address" spellCheck={false} />
            <button className="btn primary" type="submit">
              Look up
            </button>
          </form>
          <div style={{ maxWidth: 360 }}>
            <ChainChoice
              address={query}
              chain={chainFor(query, queryChain)}
              onChange={setQueryChain}
              hint="Labels are kept per chain: the same 0x address can belong to someone else on each."
            />
          </div>
          <ErrorBox error={lookupError} />
          {looked && (
            <div>
              <p className="mono small" style={{ marginBottom: 4 }}>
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
              {looked.labels.length > 0 && <Why reasons={reasons(ruleById("label"))} />}
            </div>
          )}
        </section>

        <section className="panel" style={{ display: "grid", gap: 12 }}>
          <h2>Add your own label</h2>
          <p className="muted small">
            Saved on this computer only, in your labels folder; look the address up above to remove one again. Your
            labels win ties with built-in ones. A service label
            (exchange, mixer, payment service…) at Medium or High stops every later trace at this address; perpetrators'
            and individuals' wallets are followed through.
          </p>
          <form onSubmit={add} style={{ display: "grid", gap: 12 }}>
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
                <input value={form.entity} onChange={(e) => setForm({ ...form, entity: e.target.value })} placeholder="e.g. Example Exchange" required />
              </label>
              <label className="field">
                <span>Category</span>
                <select
                  required
                  value={form.category}
                  onChange={(e) => setForm({ ...form, category: e.target.value as EntityCategory })}
                >
                  <option value="" disabled>
                    Choose…
                  </option>
                  {CATEGORY_ORDER.map((c) => (
                    <option key={c} value={c}>
                      {CATEGORY_NAMES[c]}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                <span>How sure are you?</span>
                <select
                  required
                  value={form.confidence}
                  onChange={(e) => setForm({ ...form, confidence: e.target.value as AddLabelRequest["confidence"] })}
                >
                  <option value="" disabled>
                    Choose…
                  </option>
                  <option value="high">High: confirmed by the owner or an official source</option>
                  <option value="medium">Medium: strong evidence</option>
                  <option value="low">Low: a hint only (never stops a trace)</option>
                </select>
              </label>
              <label className="field">
                <span>Source (link or reference)</span>
                <input value={form.source ?? ""} onChange={(e) => setForm({ ...form, source: e.target.value })} placeholder="optional" />
              </label>
              <label className="field" style={{ gridColumn: "1 / -1" }}>
                <span>Note</span>
                <input value={form.note ?? ""} onChange={(e) => setForm({ ...form, note: e.target.value })} placeholder="optional" />
              </label>
            </div>
            <div className="actions">
              <button className="btn primary" type="submit">
                Save label
              </button>
            </div>
            {added && <p className="small">{added}</p>}
            <ErrorBox error={addError} />
          </form>
        </section>

        <WithdrawalSeed chain={withdrawal} />

        <section className="panel" style={{ display: "grid", gap: 12 }}>
          <div className="panel-head" style={{ marginBottom: 0 }}>
            <h2>Sanctions list</h2>
            <button className="btn" type="button" onClick={updateOfac} disabled={ofacBusy}>
              {ofacBusy ? "Updating…" : "Update the OFAC list now"}
            </button>
          </div>
          <p className="muted small">Downloads the current US Treasury OFAC SDN list. Of that one and OpenChainTrail's own copy, the newer counts.</p>
          {ofac && (
            <p className="small">
              Updated: {formatInt(ofac.addresses)} addresses from {ofac.entries} sanctioned entries, list dated {ofac.as_of}.
            </p>
          )}
          <ErrorBox error={ofacError} />
        </section>

        <section className="panel">
          <div className="panel-head">
            <h2>Label sources</h2>
            {packs.data && (
              <span className="muted small">
                {formatInt(packs.data.reduce((s, p) => s + p.labels, 0))} labels in {packs.data.length} packs
              </span>
            )}
          </div>
          <p className="small muted" style={{ maxWidth: "80ch" }}>
            Label data comes from the sources listed below, each under its own licence (shown with the pack). It
            includes GraphSense TagPacks (MIT); the Ransomwhere dataset by Jack Cable and the ransomware payments
            dataset of Paquet-Clouston, Haslhofer and Dupont and the mining-pool dataset of Romiti, Judmayer, Zamyatin
            and Haslhofer (all CC BY 4.0); public sector information licensed
            under the Open Government Licence v3.0 (the UK sanctions list); the EU consolidated sanctions list (©
            European Union, CC BY 4.0); and US government works. A label is the named source's attribution, not
            proof. If one is wrong, open the address and use “Report this label as wrong”.
          </p>
          {packs.loading && <Loading what="Loading packs…" />}
          <ErrorBox error={packs.error} />
          {/* The list of packs opens in place (ADR-0055, ADR-0085); the credits above stay on screen. */}
          {packs.data && (
            <details className="fold pack-fold">
              <summary>
                The {formatInt(packs.data.length)} packs: each one's source, licence and date
              </summary>
              <label className="field" style={{ maxWidth: "32rem", marginTop: 8 }}>
                <span>Find a source</span>
                <input type="search" value={packQuery} onChange={(e) => setPackQuery(e.target.value)} placeholder="OFAC, exchange, CC BY, Tron…" />
              </label>
              <p className="small muted" role="status">
                {packWords.length === 0 ? `${formatInt(packs.data.length)} packs` : shownPacks.length === 0 ? "No pack matches." : `${formatInt(shownPacks.length)} of them match`}
              </p>
              <div className="pack-list">
                {shownPacks.map((p) => (
                  <div key={p.id} className="pack">
                    <strong>{p.title}</strong>
                    <span className="muted small" style={{ textAlign: "right" }}>
                      {p.labels === 0 && p.codes ? `${formatInt(p.codes)} contract codes` : p.labels === 0 && p.keys ? `${formatInt(p.keys)} company keys` : p.labels === 0 && p.changes ? `${formatInt(p.changes)} change addresses` : p.labels === 0 && p.lenders ? `${formatInt(p.lenders)} fee payers` : `${formatInt(p.labels)} labels`}
                    </span>
                    <span className="small muted">
                      {p.as_of ? `As of ${p.as_of}. ` : ""}
                      {p.origin === "label file" ? "Fetched since this version was built. " : ""}
                      {p.licence}.{" "}
                      {/^https?:\/\//.test(p.source) ? (
                        <a href={p.source} target="_blank" rel="noreferrer noopener">
                          Source
                        </a>
                      ) : (
                        p.source
                      )}
                    </span>
                    <span className="small muted mono" style={{ textAlign: "right" }}>
                      {p.id}
                    </span>
                  </div>
                ))}
              </div>
            </details>
          )}
        </section>
      </div>
    </div>
  );
}
