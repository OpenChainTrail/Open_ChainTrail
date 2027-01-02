import { type FormEvent, type ReactNode, useEffect, useState } from "react";
import { call } from "../api/client";
import type { SettingsView as Settings } from "../api/types";
import { ErrorBox, Loading, useLoad } from "../components/bits";
import { Announce } from "../components/Announce";
import { KeySteps } from "../components/KeySetup";
import { ForgetSection, ProxySection, WhoSees } from "../components/Privacy";
import { ThemeSection } from "../components/ThemeChoice";
import { href } from "../lib/route";
import { DamagedSettings } from "../components/DamagedSettings";
import { KeychainLocked, keyKept, plainKeys, savedRow } from "../components/Keychain";
import { LabelSection, useLabelUpdates } from "../components/LabelUpdate";
import { UpdateSection } from "../components/UpdateCheck";
import { ADDRESS_LABELS, looksByItself } from "../lib/labelUpdate";

type KeyCommand =
  | "settings_set_alchemy_key"
  | "settings_set_infura_key"
  | "settings_set_trongrid_key"
  | "settings_set_fastnear_key"
  | "settings_set_blockscout_key";

/** The four parts, in the menu's order. */
const GROUPS = [
  ["keys", "Keys"],
  ["appearance", "Appearance"],
  ["privacy", "Privacy"],
  ["updates", "Updates"],
] as const;

/** The part a link's `section` stands in; Keys when there is none. */
function groupOf(section: string | undefined): (typeof GROUPS)[number][0] {
  if (section === "appearance") return "appearance";
  if (section === "updates" || section === "version" || section === ADDRESS_LABELS) return "updates";
  if (section === "privacy" || section === "who-sees" || section === "proxy" || section === "forget" || section?.startsWith("privacy-")) return "privacy";
  return "keys";
}

/** Settings kept on this computer, in four parts with a menu beside them (ADR-0202). First the keys,
 * each folded to its name and whether one is saved (a link to a key opens it): the Alchemy key every Ethereum trace and lookup reads with,
 * the Infura key "Check secondary source" checks Ethereum and rollup facts with (ADR-0023, ADR-0026), and the optional TronGrid
 * key that makes Tron faster (ADR-0020) and FastNEAR's for swaps through NEAR Intents (ADR-0125) and Blockscout's, Ethereum's backup (ADR-0193). A key is never shown again once saved.
 * Then how the app looks, who sees your lookups, the proxy, Forget my data, the weekly look for new address labels (ADR-0130) and the version;
 * `section` scrolls to one part (`#/settings/privacy-bitcoin`). */
export function SettingsView({ section, version = null }: { section?: string; version?: string | null } = {}) {
  const loaded = useLoad(() => call("settings_get", {}), []);
  const [settings, setSettings] = useState<Settings | null>(null);
  const current = settings ?? loaded.data;
  const labels = useLabelUpdates();
  // Once more when both are read: their lines above the part move it down.
  const ready = !loaded.loading && labels.view !== null;
  const show = (id: string | undefined) => {
    const part = id ? document.getElementById(id) : null;
    // What a link leads to is opened, and so is the row it stands in.
    for (let e: HTMLElement | null = part; e; e = e.parentElement) if (e instanceof HTMLDetailsElement) e.open = true;
    const row = part?.closest<HTMLElement>("section")?.querySelector<HTMLDetailsElement>(":scope > details.set-row");
    if (row && (part?.tagName === "SECTION" || part?.tagName === "H3")) row.open = true;
    part?.scrollIntoView({ block: "start" });
  };
  useEffect(() => show(section), [section, ready]);
  const group = groupOf(section);

  return (
    <div className="page">
      <div className="page-inner settings">
        <div className="settings-menu">
          <h1>Settings</h1>
          <nav aria-label="Parts of Settings">
            {GROUPS.map(([id, name]) => (
              <a key={id} href={href({ page: "settings", section: id })} aria-current={group === id ? "true" : undefined} onClick={() => show(id)}>
                {name}
              </a>
            ))}
          </nav>
        </div>
        <div className="settings-parts">
        {loaded.loading && !current && <Loading what="Reading settings…" />}
        <ErrorBox error={loaded.error} />
        {current && <DamagedSettings settings={current} onSaved={setSettings} />}
        {current && <KeychainLocked settings={current} onSaved={setSettings} />}

        <section id="keys" className="set-part" aria-labelledby="keys-head">
          <h2 id="keys-head">Keys</h2>
          <p className="muted">Bitcoin and Tron work without one. All keys are free and stay on this computer.</p>
          <div className="set-rows">
        <KeySection
          open={section === "alchemy-key"}
          id="alchemy-key"
          name="Alchemy"
          what="Needed for Ethereum, Arbitrum, OP Mainnet and Base"
          needed
          command="settings_set_alchemy_key"
          set={current?.alchemy_key_set}
          end={current?.alchemy_key_end}
          unread={Boolean(current?.keychain_problem)}
          plain={plainKeys(current)}
          check={current?.alchemy_check}
          onSaved={setSettings}
          inputLabel="Alchemy API key"
          placeholder="the API key of your Alchemy app"
          savedText="Ethereum, Arbitrum, OP Mainnet and Base traces and lookups read from Alchemy."
          missingText="No key saved: Ethereum, Arbitrum, OP Mainnet and Base traces and lookups cannot run until you add one."
          intro={
            <>
              <p className="small" style={{ maxWidth: "75ch" }}>
                OpenChainTrail reads Ethereum and its rollups Arbitrum One, OP Mainnet and Base from Alchemy: transactions,
                address details, balances and address histories. Alchemy needs a free API key, so{" "}
                <strong>traces and lookups on these chains need your own key</strong> (one key serves all four).
                Bitcoin and Tron need none, but with this key “Check secondary source” covers more of a Tron trace: Alchemy's Tron node is
                the second source for payments and for whole TRX histories.
              </p>
              <KeySteps which="alchemy" />
            </>
          }
          privacy={
            <>
              {keyKept(current)}. It is sent only to Alchemy's hosts (eth-, arb-, opt-, base-, bnb-, polygon-, avax-, linea-, unichain- and scroll-mainnet.g.alchemy.com, and tron-mainnet.g.alchemy.com for Tron): in a request
              header when traces read these chains and a second source is asked about Tron, and
              in the request address when it is the second source of traces made before OpenChainTrail read Ethereum from Alchemy.
              It is never shown again, and never goes into reports, exports or logs. Alchemy's free plan allows 30
              million compute units a month; OpenChainTrail keeps under its per-second limit, and a trace of 20 addresses
              uses a few tens of thousands.
            </>
          }
        />

        <KeySection
          open={section === "infura-key"}
          id="infura-key"
          name="Infura"
          what="Second source for the same chains"
          command="settings_set_infura_key"
          set={current?.infura_key_set}
          end={current?.infura_key_end}
          unread={Boolean(current?.keychain_problem)}
          plain={plainKeys(current)}
          check={current?.infura_check}
          onSaved={setSettings}
          inputLabel="Infura API key"
          placeholder="32 letters a-f and digits"
          savedText="“Check secondary source” asks Infura about Ethereum, Arbitrum, OP Mainnet and Base."
          missingText="No key saved: Ethereum has a second source for about the last week only; Arbitrum, OP Mainnet and Base have none."
          intro={
            <>
              <p className="small" style={{ maxWidth: "75ch" }}>
                <strong>Check secondary source</strong> checks what a trace read from Alchemy against a second, independent
                source: Infura's archive node. It checks every transaction against Infura's own copy; internal
                transfers and whole ether histories by balances and transaction counts; token histories by Infura's
                event search, or by token balances when the window is too wide. What it cannot check is listed as not
                confirmed, never as agreed. Infura needs a free API key. Without one, only a free public node checks
                Ethereum facts, and it keeps about a week of receipts.
              </p>
              <KeySteps which="infura" />
            </>
          }
          privacy={
            <>
              {keyKept(current)}. It is sent only to Infura (mainnet.infura.io, and the
              arbitrum-, optimism- and base-mainnet.infura.io nodes for those traces), in the address of the requests “Check secondary source” makes, which is the only way Infura reads keys. It is never shown again, and
              never goes into reports, exports or logs. Infura's free plan allows 3 million credits a day; OpenChainTrail
              keeps under its per-second limit, and verifying a trace of 100 transactions uses a few tens of thousands.
            </>
          }
        />

        <KeySection
          open={section === "trongrid-key"}
          id="trongrid-key"
          name="TronGrid"
          what="Makes Tron faster"
          command="settings_set_trongrid_key"
          set={current?.trongrid_key_set}
          end={current?.trongrid_key_end}
          unread={Boolean(current?.keychain_problem)}
          plain={plainKeys(current)}
          check={current?.trongrid_check}
          onSaved={setSettings}
          inputLabel="TronGrid API key"
          placeholder="like 1a2b3c4d-…"
          savedText="Tron traces and “Check secondary source” send it to TronGrid, which allows them more requests."
          missingText="No key saved: Tron works without one, at the slower pace TronGrid allows anyone."
          intro={
            <>
              <p className="small" style={{ maxWidth: "75ch" }}>
                Tron traces read from TronGrid, and <strong>Check secondary source</strong> checks Tron facts against TronGrid's
                node and another company's: Alchemy's with your Alchemy key, or ZAN's public one without it or when Alchemy does
                not answer. TronGrid works
                without a key, but limits requests without one, so long Tron traces are slow. A free key raises the limit.
              </p>
              <ol className="small" style={{ display: "grid", gap: 4, margin: 0, paddingLeft: 20, maxWidth: "75ch" }}>
                <li>
                  Create a free account at{" "}
                  <a href="https://www.trongrid.io/" target="_blank" rel="noreferrer noopener">
                    trongrid.io
                  </a>
                  .
                </li>
                <li>
                  In its dashboard, open <strong>API Keys</strong> and create one (any name will do).
                </li>
                <li>Copy the key, paste it below and press Save. It is tried once before it is kept.</li>
              </ol>
              <p className="small" style={{ maxWidth: "75ch" }}>
                On the key's own settings page, leave the User-Agent, API and contract-address allowlists and JWT off:
                with any of them on, TronGrid refuses OpenChainTrail's requests.
              </p>
            </>
          }
          privacy={
            <>
              {keyKept(current)}. It is sent only to api.trongrid.io, in the
              TRON-PRO-API-KEY header of its requests, which is how TronGrid reads keys. It is never shown again, and
              never goes into reports, exports or logs.
            </>
          }
        />

        <KeySection
          open={section === "fastnear-key"}
          id="fastnear-key"
          name="FastNEAR"
          what="Follows more swaps through NEAR Intents"
          command="settings_set_fastnear_key"
          set={current?.fastnear_key_set}
          end={current?.fastnear_key_end}
          unread={Boolean(current?.keychain_problem)}
          plain={plainKeys(current)}
          check={current?.fastnear_check}
          onSaved={setSettings}
          inputLabel="FastNEAR API key"
          placeholder="the key from its dashboard"
          savedText="Lookups of NEAR's ledger send it to FastNEAR, which allows them more requests."
          missingText="No key saved: it works without one, for a trace or two at a time."
          intro={
            <>
              <p className="small" style={{ maxWidth: "75ch" }}>
                Where a trace pays into <strong>NEAR Intents</strong>, a service that swaps coins across chains, NEAR's
                public ledger says what was paid out for it. OpenChainTrail reads that ledger through FastNEAR. Without a key
                FastNEAR answers about ten requests and then none for some minutes: enough for a trace or two. With a free
                key it does not stop there.
              </p>
              <ol className="small" style={{ display: "grid", gap: 4, margin: 0, paddingLeft: 20, maxWidth: "75ch" }}>
                <li>
                  Sign in at{" "}
                  <a href="https://dashboard.fastnear.com/" target="_blank" rel="noreferrer noopener">
                    dashboard.fastnear.com
                  </a>
                  .
                </li>
                <li>Create an API key. A new account comes with 500,000 free credits that do not expire: do not buy more.</li>
                <li>Copy the key, paste it below and press Save. It is tried once before it is kept.</li>
              </ol>
            </>
          }
          privacy={
            <>
              {keyKept(current)}. It is sent only to FastNEAR
              (transfers.main.fastnear.com, tx.main.fastnear.com and rpc.mainnet.fastnear.com), in the Authorization header of
              its requests. It is never shown again, and never goes into reports, exports or logs.
            </>
          }
        />

        <KeySection
          open={section === "blockscout-key"}
          id="blockscout-key"
          name="Blockscout"
          what="Backup for Ethereum"
          command="settings_set_blockscout_key"
          set={current?.blockscout_key_set}
          end={current?.blockscout_key_end}
          unread={Boolean(current?.keychain_problem)}
          plain={plainKeys(current)}
          check={current?.blockscout_check}
          onSaved={setSettings}
          inputLabel="Blockscout API key"
          placeholder="like proapi_…"
          savedText="Used when Alchemy does not answer."
          missingText="No key saved."
          intro={
            <p className="small" style={{ maxWidth: "75ch" }}>
              Reads Ethereum when Alchemy does not answer, for payments since January 2024. Free key:{" "}
              <a href="https://dev.blockscout.com/" target="_blank" rel="noreferrer noopener">
                dev.blockscout.com
              </a>
              .
            </p>
          }
          privacy={<>{keyKept(current)}. It is sent only to api.blockscout.com, and never goes into reports, exports or logs.</>}
        />
          </div>
        </section>

        <ThemeSection />

        <section id="privacy" className="set-part" aria-labelledby="privacy-head">
          <h2 id="privacy-head">Privacy</h2>
          <div className="set-rows">
            <WhoSees weekly={looksByItself(labels.view)} />
            <ProxySection settings={current ?? null} onSaved={setSettings} />
            <ForgetSection />
          </div>
        </section>

        <section id="updates" className="set-part" aria-labelledby="updates-head">
          <h2 id="updates-head">Updates</h2>
          <div className="set-rows">
            <LabelSection labels={labels} />
            <UpdateSection version={version} labels={labels.view} />
          </div>
        </section>
        </div>
      </div>
    </div>
  );
}

function KeySection(props: {
  /** Opened by a link to this key (`#/settings/alchemy-key`). */
  open: boolean;
  id: string;
  name: string;
  /** What it is for, in a few words. */
  what: string;
  /** Some chains do not work without it. */
  needed?: boolean;
  command: KeyCommand;
  set: boolean | undefined;
  end: string | null | undefined;
  /** The saved keys are in a keychain that does not open: whether this one is among them is not known. */
  unread: boolean;
  /** It is in the settings file as it was typed, no keychain being there: said on the closed row too. */
  plain: boolean;
  check: string | undefined;
  onSaved: (s: Settings) => void;
  inputLabel: string;
  placeholder: string;
  savedText: string;
  missingText: string;
  intro: ReactNode;
  privacy: ReactNode;
}) {
  const [open, setOpen] = useState(props.open);
  const [linked, setLinked] = useState(props.open);
  if (linked !== props.open) {
    setLinked(props.open);
    if (props.open) setOpen(true);
  }
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const send = async (value: string) => {
    setError(null);
    setBusy(true);
    try {
      props.onSaved(await call(props.command, { key: value }));
      setKey("");
    } catch (err) {
      setError(err);
    } finally {
      setBusy(false);
    }
  };
  const save = (e: FormEvent) => {
    e.preventDefault();
    void send(key.trim());
  };
  const known = props.set !== undefined;
  const missing = known && !props.set && !props.unread;

  return (
    <details className="set-row key-fold" aria-labelledby={props.id} open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>
        <h3 id={props.id}>{props.name}</h3>
        <span className={missing && props.needed ? "caution-text" : "muted"}>{props.what}</span>
        {known && (
          <span className="set-act">
            {(props.set || props.unread) && <span className="small muted">{props.set ? savedRow(props.end, props.plain) : "Could not be read"}</span>}{" "}
            <span className={missing && props.needed ? "btn primary" : "set-link"}>{missing ? "Add key" : "Change"}</span>
          </span>
        )}
      </summary>
      <div className="set-body">
      {props.intro}
      {known && (props.set || !props.unread) && (
        <p className="small" role="status">
          {props.set ? (
            <>
              A key ending in <strong className="mono">…{props.end}</strong> is saved: {props.savedText}
            </>
          ) : (
            <>{props.missingText}</>
          )}
        </p>
      )}
      {props.check && <p className="small">{props.check}</p>}
      <Announce text={props.check} />
      <form onSubmit={save} style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "end" }}>
        <label className="field" style={{ flex: "1 1 22rem" }}>
          <span>{props.set ? "Replace the key" : props.inputLabel}</span>
          <input
            className="mono"
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={key}
            onChange={(e) => setKey(e.target.value)}
            placeholder={props.placeholder}
            aria-describedby={`${props.id}-privacy`}
          />
        </label>
        <button className="btn primary" type="submit" disabled={busy || key.trim().length === 0}>
          {busy ? "Trying the key…" : "Save"}
        </button>
        {props.set && (
          <button className="btn" type="button" onClick={() => void send("")} disabled={busy}>
            Remove key
          </button>
        )}
      </form>
      <ErrorBox error={error} />
      <details className="fold">
        <summary>Where this key goes</summary>
        <p id={`${props.id}-privacy`} className="small" style={{ maxWidth: "75ch" }}>
          {props.privacy}
        </p>
      </details>
      </div>
    </details>
  );
}
