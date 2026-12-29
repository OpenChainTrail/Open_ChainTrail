import { Fragment, type FormEvent, type ReactNode, useEffect, useState } from "react";
import { call } from "../api/client";
import type { SettingsView as Settings } from "../api/types";
import { ErrorBox, Loading, useLoad } from "../components/bits";
import { Announce } from "../components/Announce";
import { KeySteps } from "../components/KeySetup";
import { ForgetSection, ProxySection, WhoSees } from "../components/Privacy";
import { ThemeSection } from "../components/ThemeChoice";
import { href } from "../lib/route";
import { DamagedSettings } from "../components/DamagedSettings";
import { KeychainLocked, keyKept } from "../components/Keychain";
import { LabelSection, useLabelUpdates } from "../components/LabelUpdate";
import { UpdateSection } from "../components/UpdateCheck";
import { ADDRESS_LABELS, looksByItself } from "../lib/labelUpdate";

type KeyCommand =
  | "settings_set_alchemy_key"
  | "settings_set_infura_key"
  | "settings_set_trongrid_key"
  | "settings_set_tronscan_key"
  | "settings_set_fastnear_key";

/** Settings kept on this computer: how the app looks and who sees your lookups first, then the keys,
 * each folded to its title and whether one is saved (a link to a key opens it): the Alchemy key every Ethereum trace and lookup reads with,
 * the Infura key "Verify facts" checks Ethereum and rollup facts with (ADR-0023, ADR-0026), and the optional TronGrid
 * and Tronscan keys that make Tron faster (ADR-0020) and FastNEAR's for swaps through NEAR Intents (ADR-0125). A key is never shown again once saved.
 * Then the proxy, Forget my data, the weekly look for new address labels (ADR-0130) and the version;
 * `section` scrolls to one part (`#/settings/privacy-bitcoin`). */
export function SettingsView({ section, version = null }: { section?: string; version?: string | null } = {}) {
  const loaded = useLoad(() => call("settings_get", {}), []);
  const [settings, setSettings] = useState<Settings | null>(null);
  const current = settings ?? loaded.data;
  const labels = useLabelUpdates();
  // Once more when both are read: their lines above the part move it down.
  const ready = !loaded.loading && labels.view !== null;
  useEffect(() => {
    const part = section ? document.getElementById(section) : null;
    if (part instanceof HTMLDetailsElement) part.open = true;
    part?.scrollIntoView({ block: "start" });
  }, [section, ready]);

  return (
    <div className="page">
      <div className="page-inner">
        <header style={{ display: "grid", gap: 8 }}>
          <h1>Settings</h1>
          <p className="muted" style={{ maxWidth: "70ch" }}>
            Kept on this computer only.
          </p>
          <p className="small">
            API keys:{" "}
            {[["alchemy-key", "Alchemy"], ["infura-key", "Infura"], ["trongrid-key", "TronGrid"], ["tronscan-key", "Tronscan"], ["fastnear-key", "FastNEAR"]].map(([id, name], i) => (
              <Fragment key={id}>
                {i > 0 && " · "}
                <a href={href({ page: "settings", section: id })}>{name}</a>
              </Fragment>
            ))}
            . Also: <a href={href({ page: "settings", section: "who-sees" })}>Who sees your lookups</a> ·{" "}
            <a href={href({ page: "settings", section: ADDRESS_LABELS })}>Address labels</a> ·{" "}
            <a href={href({ page: "settings", section: "version" })}>Version</a>
          </p>
        </header>
        {loaded.loading && !current && <Loading what="Reading settings…" />}
        <ErrorBox error={loaded.error} />
        {current && <DamagedSettings settings={current} onSaved={setSettings} />}
        {current && <KeychainLocked settings={current} onSaved={setSettings} />}

        <ThemeSection />

        <KeySection
          open={section === "alchemy-key"}
          id="alchemy-key"
          title="Alchemy key (needed for Ethereum, Arbitrum, OP Mainnet and Base)"
          command="settings_set_alchemy_key"
          set={current?.alchemy_key_set}
          end={current?.alchemy_key_end}
          unread={Boolean(current?.keychain_problem)}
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
                Bitcoin and Tron need none.
              </p>
              <KeySteps which="alchemy" />
            </>
          }
          privacy={
            <>
              {keyKept(current)}. It is sent only to Alchemy's hosts (eth-, arb-, opt- and base-mainnet.g.alchemy.com): in a request
              header when traces read these chains, and
              in the request address when Verify facts checks traces made before OpenChainTrail read Ethereum from Alchemy.
              It is never shown again, and never goes into reports, exports or logs. Alchemy's free plan allows 30
              million compute units a month; OpenChainTrail keeps under its per-second limit, and a trace of 20 addresses
              uses a few tens of thousands.
            </>
          }
        />

        <KeySection
          open={section === "infura-key"}
          id="infura-key"
          title="Infura key (needed to verify Ethereum, Arbitrum, OP Mainnet and Base facts)"
          command="settings_set_infura_key"
          set={current?.infura_key_set}
          end={current?.infura_key_end}
          unread={Boolean(current?.keychain_problem)}
          check={current?.infura_check}
          onSaved={setSettings}
          inputLabel="Infura API key"
          placeholder="32 letters a-f and digits"
          savedText="Verify facts checks Ethereum, Arbitrum, OP Mainnet and Base facts against Infura."
          missingText="No key saved: Verify facts can check only about the last week of Ethereum facts, so older traces stay not verified, and cannot check Arbitrum, OP Mainnet or Base traces at all."
          intro={
            <>
              <p className="small" style={{ maxWidth: "75ch" }}>
                <strong>Verify facts</strong> checks what a trace read from Alchemy against a second, independent
                source: Infura's archive node. It checks every transaction against Infura's own copy; internal
                transfers and whole ether histories by balances and transaction counts; token histories by Infura's
                event search, or by token balances when the window is too wide. What it cannot check is listed as not
                verified, never as passed. Infura needs a free API key. Without one, only a free public node checks
                Ethereum facts, and it keeps about a week of receipts.
              </p>
              <KeySteps which="infura" />
            </>
          }
          privacy={
            <>
              {keyKept(current)}. It is sent only to Infura (mainnet.infura.io, and the
              arbitrum-, optimism- and base-mainnet.infura.io nodes for those traces), in the address of the requests Verify facts makes, which is the only way Infura reads keys. It is never shown again, and
              never goes into reports, exports or logs. Infura's free plan allows 3 million credits a day; OpenChainTrail
              keeps under its per-second limit, and verifying a trace of 100 transactions uses a few tens of thousands.
            </>
          }
        />

        <KeySection
          open={section === "trongrid-key"}
          id="trongrid-key"
          title="TronGrid key (optional: faster Tron)"
          command="settings_set_trongrid_key"
          set={current?.trongrid_key_set}
          end={current?.trongrid_key_end}
          unread={Boolean(current?.keychain_problem)}
          check={current?.trongrid_check}
          onSaved={setSettings}
          inputLabel="TronGrid API key"
          placeholder="like 1a2b3c4d-…"
          savedText="Tron traces and Verify facts send it to TronGrid, which allows them more requests."
          missingText="No key saved: Tron works without one, at the slower pace TronGrid allows anyone."
          intro={
            <>
              <p className="small" style={{ maxWidth: "75ch" }}>
                Tron traces read from TronGrid, and <strong>Verify facts</strong> checks Tron facts against TronGrid's
                node and Tronscan. Both work without a key, but limit requests without one, so long Tron traces are slow.
                A free key raises the limit; nothing else changes.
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
          open={section === "tronscan-key"}
          id="tronscan-key"
          title="Tronscan key (optional: faster Tron checks)"
          command="settings_set_tronscan_key"
          set={current?.tronscan_key_set}
          end={current?.tronscan_key_end}
          unread={Boolean(current?.keychain_problem)}
          check={current?.tronscan_check}
          onSaved={setSettings}
          inputLabel="Tronscan API key"
          placeholder="like 1a2b3c4d-…"
          savedText="Tron traces and Verify facts send it to Tronscan, which allows them more requests."
          missingText="No key saved: Tronscan works without one, at about one request a second."
          intro={
            <>
              <p className="small" style={{ maxWidth: "75ch" }}>
                Tronscan is a second, independent operator: Verify facts checks Tron transactions and whole
                histories against it, and traces ask it first for address details (activity counts) and for block
                heights. Verify facts never checks a fact against the source that gave it. A free key lets these go
                faster.
              </p>
              <ol className="small" style={{ display: "grid", gap: 4, margin: 0, paddingLeft: 20, maxWidth: "75ch" }}>
                <li>
                  Sign in at{" "}
                  <a href="https://tronscan.org/" target="_blank" rel="noreferrer noopener">
                    tronscan.org
                  </a>
                  , open <strong>Developer</strong>, then <strong>API</strong>.
                </li>
                <li>
                  Press <strong>Create API Key</strong> (any name will do).
                </li>
                <li>Copy the key, paste it below and press Save. It is tried once before it is kept.</li>
              </ol>
              <p className="small" style={{ maxWidth: "75ch" }}>
                Tronscan's terms exclude citizens and residents of some places (mainland China, Taiwan, Hong Kong, the
                United States and Singapore) and sanctioned parties: check that you may use it. This applies with or
                without a key.
              </p>
            </>
          }
          privacy={
            <>
              {keyKept(current)}. It is sent only to apilist.tronscanapi.com, in the
              TRON-PRO-API-KEY header of its requests. It is never shown again, and never goes into reports, exports or
              logs.
            </>
          }
        />

        <KeySection
          open={section === "fastnear-key"}
          id="fastnear-key"
          title="FastNEAR key (optional: more swaps through NEAR Intents)"
          command="settings_set_fastnear_key"
          set={current?.fastnear_key_set}
          end={current?.fastnear_key_end}
          unread={Boolean(current?.keychain_problem)}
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

        <WhoSees weekly={looksByItself(labels.view)} />
        <ProxySection settings={current ?? null} onSaved={setSettings} />
        <ForgetSection />
        <LabelSection labels={labels} />
        <UpdateSection version={version} labels={labels.view} />
      </div>
    </div>
  );
}

function KeySection(props: {
  /** Opened by a link to this key (`#/settings/alchemy-key`). */
  open: boolean;
  id: string;
  title: string;
  command: KeyCommand;
  set: boolean | undefined;
  end: string | null | undefined;
  /** The saved keys are in a keychain that does not open: whether this one is among them is not known. */
  unread: boolean;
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

  return (
    <details className="panel key-fold" aria-labelledby={props.id} open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>
        <h2 id={props.id}>{props.title}</h2>
        {known && <span className="small muted">{props.set ? `Saved, ending in …${props.end}` : props.unread ? "Could not be read" : "No key saved"}</span>}
      </summary>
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
    </details>
  );
}
