// "Remove my label" under a looked-up address on the Labels page: the user's own labels only
// (review 5, security m6). Asks once in place, then says what is left at the address.

import { useRef, useState } from "react";
import { call } from "../api/client";
import type { Chain, LabelView } from "../api/types";
import { CHAIN_NAMES } from "../lib/assets";
import { useFocusLater } from "../lib/focus";
import { ownLabelNames, removedText } from "../lib/ownLabels";
import { ErrorBox } from "./bits";

export function OwnLabels({
  address,
  chain,
  labels,
  onChange,
}: {
  address: string;
  chain: Chain;
  labels: LabelView[];
  onChange: (labels: LabelView[]) => void;
}) {
  const names = ownLabelNames(labels);
  const [asking, setAsking] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);
  const [error, setError] = useState<unknown>(null);
  const confirmButton = useRef<HTMLButtonElement>(null);
  const status = useRef<HTMLParagraphElement>(null);
  const focusLater = useFocusLater();
  if (names.length === 0 && !done && !error) return null;
  const remove = async (entity: string) => {
    setError(null);
    try {
      const left = await call("label_remove", { address, chain, entity });
      focusLater(() => status.current);
      setAsking(null);
      setDone(removedText(entity, address, CHAIN_NAMES[chain], left.length));
      onChange(left);
    } catch (e) {
      setError(e);
    }
  };
  return (
    <div className="own-labels" style={{ display: "grid", gap: 8, marginTop: 8 }}>
      {names.map((entity) =>
        asking === entity ? (
          <p key={entity} className="small">
            Remove your label “{entity}” from this address? Only your own label goes; labels from other sources stay.{" "}
            <button type="button" className="btn" ref={confirmButton} onClick={() => void remove(entity)}>
              Remove my label
            </button>{" "}
            <button type="button" className="btn subtle" onClick={() => setAsking(null)}>
              Keep it
            </button>
          </p>
        ) : (
          <p key={entity}>
            <button
              type="button"
              className="btn subtle"
              onClick={() => {
                focusLater(() => confirmButton.current);
                setDone(null);
                setAsking(entity);
              }}
            >
              Remove my label “{entity}”…
            </button>
          </p>
        ),
      )}
      {done && (
        <p className="small" role="status" tabIndex={-1} ref={status}>
          {done}
        </p>
      )}
      <ErrorBox error={error} />
    </div>
  );
}
