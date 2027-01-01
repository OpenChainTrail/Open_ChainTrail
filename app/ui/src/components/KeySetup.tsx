import { type FormEvent, useId, useRef, useState } from "react";
import { call } from "../api/client";
import type { SettingsView } from "../api/types";
import { KEY_NAMES, type NeededKey, keysChanged } from "../lib/keys";
import { privacyAnchor } from "../lib/privacy";
import { href } from "../lib/route";
import { ErrorBox, useLoad } from "./bits";
import { KeychainLocked, keyKept } from "./Keychain";
import { Announce } from "./Announce";
import { useFocusLater } from "../lib/focus";

const SIGN_UP: Record<NeededKey, { url: string; host: string }> = {
  alchemy: { url: "https://dashboard.alchemy.com/signup", host: "dashboard.alchemy.com" },
  infura: { url: "https://app.infura.io/register", host: "app.infura.io" },
};

/** Simple drawings for the Alchemy steps: generic panels drawn here, not pictures of the
 * provider's site (its pages change; these show only what to look for). */
function StepPicture({ step }: { step: 1 | 2 | 3 }) {
  const frame = (
    <>
      <rect x="1" y="1" width="158" height="94" rx="8" className="kp-frame" />
      <rect x="1" y="1" width="158" height="16" rx="8" className="kp-bar" />
      <circle cx="11" cy="9" r="2.5" className="kp-dot" />
      <circle cx="19" cy="9" r="2.5" className="kp-dot" />
      <circle cx="27" cy="9" r="2.5" className="kp-dot" />
    </>
  );
  return (
    <svg className="key-picture" viewBox="0 0 160 96" width="160" height="96" aria-hidden="true" focusable="false">
      {frame}
      {step === 1 && (
        <>
          <text x="14" y="34" className="kp-text">
            Sign up, free
          </text>
          <rect x="14" y="41" width="132" height="12" rx="3" className="kp-field" />
          <text x="18" y="50" className="kp-small">
            your email
          </text>
          <rect x="14" y="58" width="132" height="12" rx="3" className="kp-field" />
          <rect x="14" y="76" width="60" height="13" rx="4" className="kp-button" />
          <text x="22" y="85.5" className="kp-small kp-on-button">
            Create
          </text>
        </>
      )}
      {step === 2 && (
        <>
          <text x="14" y="34" className="kp-text">
            Create new app
          </text>
          <rect x="14" y="42" width="10" height="10" rx="2" className="kp-check" />
          <path d="M16 47 l2.5 2.5 l4 -5" className="kp-tick" />
          <text x="30" y="50.5" className="kp-small">
            Ethereum · Mainnet
          </text>
          <rect x="14" y="58" width="10" height="10" rx="2" className="kp-field" />
          <text x="30" y="66.5" className="kp-small kp-faint">
            other networks: optional
          </text>
          <rect x="14" y="76" width="60" height="13" rx="4" className="kp-button" />
          <text x="22" y="85.5" className="kp-small kp-on-button">
            Create
          </text>
        </>
      )}
      {step === 3 && (
        <>
          <text x="14" y="34" className="kp-text">
            API Key
          </text>
          <rect x="14" y="42" width="104" height="14" rx="3" className="kp-field" />
          <text x="18" y="52" className="kp-small kp-mono">
            Ab3x•••••••••9Qz
          </text>
          <rect x="122" y="42" width="24" height="14" rx="3" className="kp-button" />
          <rect x="128" y="45" width="7" height="8" rx="1" className="kp-copy" />
          <rect x="131" y="47" width="7" height="8" rx="1" className="kp-copy" />
          <path d="M80 72 h46" className="kp-arrow" />
          <path d="M120 67 l6 5 l-6 5" className="kp-arrow" />
          <text x="14" y="76" className="kp-small">
            paste it
          </text>
          <text x="14" y="86" className="kp-small">
            into OpenChainTrail
          </text>
        </>
      )}
    </svg>
  );
}

/** How to get a free key, in three steps: written once, shown in Settings and wherever a page
 * stops for the key (ADR-0042). The Alchemy steps are drawn, for people who have never made
 * an API key. */
export function KeySteps({ which }: { which: NeededKey }) {
  const s = SIGN_UP[which];
  if (which === "alchemy")
    return (
      <>
        <ol className="key-steps key-steps-drawn">
          <li>
            <StepPicture step={1} />
            <div>
              <strong>Make a free account</strong> at{" "}
              <a href={s.url} target="_blank" rel="noreferrer noopener">
                {s.host}
              </a>
              . If it asks about you or what you are building, any answer will do.
            </div>
          </li>
          <li>
            <StepPicture step={2} />
            <div>
              <strong>Create an app</strong> and choose <strong>Ethereum</strong>, <strong>Mainnet</strong>, as its network.
            </div>
          </li>
          <li>
            <StepPicture step={3} />
            <div>
              <strong>Copy the app's API key</strong> and paste it below. It is tried once before it is kept.
            </div>
          </li>
        </ol>
        <p className="small muted key-more">
          Also tracing Arbitrum, OP Mainnet or Base? Turn those networks on in the same app; the same key serves them. Turn on BNB Chain, Polygon, Avalanche, Linea, Unichain and Scroll too, to see money that crosses to them. Pasting
          the whole endpoint address instead of the key works too: only the key is kept.
        </p>
      </>
    );
  return (
    <ol className="small key-steps">
      <li>
        Create a free account at{" "}
        <a href={s.url} target="_blank" rel="noreferrer noopener">
          {s.host}
        </a>{" "}
        (no card needed).
      </li>
      <li>
        Open <strong>API Keys</strong>; the first key is made for you (it must allow <strong>Ethereum Mainnet</strong>, and to
        verify those traces <strong>Arbitrum</strong>, <strong>Optimism</strong> and <strong>Base</strong> mainnets).
      </li>
      <li>
        Copy the key (or the whole endpoint address shown beside it: only the key is kept), paste it below and press Save. It
        is tried once before it is kept.
      </li>
    </ol>
  );
}

/** Cost and privacy, in two lines, beside the steps. */
function KeyFacts({ which }: { which: NeededKey }) {
  const name = KEY_NAMES[which];
  return (
    <ul className="key-facts small">
      <li>
        <strong>Cost:</strong> nothing. {name}'s free plan is enough, and it asks for no card.
      </li>
      <li>
        <strong>Privacy:</strong> {name} sees the addresses and transactions you look up on these chains, as any data source
        would.{" "}
        <a href={href({ page: "settings", section: privacyAnchor("ethereum") })}>Who sees your lookups</a>
      </li>
    </ul>
  );
}

/** What the key opens, in one line. */
const UNLOCKS: Record<NeededKey, string> = {
  alchemy:
    "Ethereum, Arbitrum, OP Mainnet and Base are read from Alchemy, which needs a free key of your own. One key serves all four; Bitcoin and Tron need none.",
  infura:
    "The second source for Ethereum, Arbitrum, OP Mainnet and Base is Infura, which needs a free key of your own.",
};

/** What Check secondary source wants the key for, in one line. */
const FOR_CHECK: Record<NeededKey, string> = {
  alchemy:
    "Some facts in this check can be listed or counted only through Alchemy, which needs a free key of your own; without it they stay not confirmed.",
  infura: UNLOCKS.infura,
};

/** The guided setup of one free key, shown in place (ADR-0042): why it is needed, the three
 * steps, a paste field. Once the provider accepts the key, every page that stopped for it is
 * told (`keysChanged`) and carries on by itself. */
export function KeySetup({
  which,
  title,
  forCheck = false,
  onSaved,
}: {
  which: NeededKey;
  /** The heading; by default "One free key, about three minutes". */
  title?: string;
  /** Set up from "Check secondary source": a check is not run again by itself (ADR-0042 point 5), so the
   * text says what the check wants the key for and to press Check secondary source again. */
  forCheck?: boolean;
  onSaved?: (s: SettingsView) => void;
}) {
  const id = useId();
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [check, setCheck] = useState<string | null>(null);
  const name = KEY_NAMES[which];
  const settings = useLoad(() => call("settings_get", {}), []).data;
  // The form goes when the key is saved: the focus goes to what replaces it.
  const focusLater = useFocusLater();
  const done = useRef<HTMLElement>(null);

  const save = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      const s = await call(which === "alchemy" ? "settings_set_alchemy_key" : "settings_set_infura_key", {
        key: key.trim(),
      });
      setKey("");
      focusLater(() => done.current);
      setCheck((which === "alchemy" ? s.alchemy_check : s.infura_check) ?? `${name} key saved.`);
      onSaved?.(s);
      keysChanged(which);
    } catch (err) {
      setError(err);
    } finally {
      setBusy(false);
    }
  };

  // The key was there all along, in a keychain that has opened now: as if it had just been saved.
  const opened = (s: SettingsView) => {
    if (!(which === "alchemy" ? s.alchemy_key_set : s.infura_key_set)) {
      if (!s.keychain_problem) setError(`There is no ${name} key in ${s.keychain_name}: paste one below.`);
      return;
    }
    focusLater(() => done.current);
    setCheck(`Read from ${s.keychain_name}.`);
    onSaved?.(s);
    keysChanged(which);
  };

  // Said once the key is saved, from a status line that was there before.
  const next = forCheck || which === "infura" ? "Press “Check secondary source” again to use it." : "Carrying on with what you asked for.";
  const said = <Announce text={check ? `${name} key saved. ${check} ${next}` : ""} />;
  if (check)
    return (
      <>
        <section className="key-setup key-setup-done" aria-labelledby={`${id}-h`} tabIndex={-1} ref={done}>
          <h3 id={`${id}-h`}>{name} key saved</h3>
          <p className="small">
            {check} {next}
          </p>
        </section>
        {said}
      </>
    );

  return (
    <>
      <section className="key-setup" aria-labelledby={`${id}-h`}>
        <h3 id={`${id}-h`}>{title ?? `One free ${name} key, about three minutes`}</h3>
        {settings && <KeychainLocked settings={settings} onSaved={opened} />}
        <p className="small">{forCheck ? FOR_CHECK[which] : UNLOCKS[which]}</p>
        <KeyFacts which={which} />
        <KeySteps which={which} />
        <form onSubmit={save} className="key-setup-form">
          <label className="field">
            <span>{name} API key</span>
            <input
              className="mono"
              type="password"
              autoComplete="off"
              spellCheck={false}
              value={key}
              onChange={(e) => setKey(e.target.value)}
              placeholder={which === "alchemy" ? "the API key of your Alchemy app" : "32 letters a-f and digits"}
              aria-describedby={`${id}-p`}
            />
          </label>
          <button className="btn primary" type="submit" disabled={busy || key.trim().length === 0}>
            {busy ? "Trying the key…" : "Save and continue"}
          </button>
        </form>
        <ErrorBox error={error} />
        <p id={`${id}-p`} className="muted small">
          {keyKept(settings)}. It is sent only to {name}, and never goes into reports, exports or logs. More in{" "}
          <a href={href({ page: "settings" })}>Settings</a>.
        </p>
      </section>
      {said}
    </>
  );
}
