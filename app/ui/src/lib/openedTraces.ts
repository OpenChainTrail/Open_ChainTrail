// Traces opened in this window, kept so Back and Forward reopen them at once (TraceView,
// AccountTraceView). "Forget my data" empties them with the cache, so that a trace read
// before it is read again.

const maps: Map<string, unknown>[] = [];

/** A new list of opened traces, emptied by `forgetOpenedTraces`. */
export function openedTraces<V>(): Map<string, V> {
  const m = new Map<string, V>();
  maps.push(m as Map<string, unknown>);
  return m;
}

/** Empties every list of opened traces. */
export function forgetOpenedTraces(): void {
  for (const m of maps) m.clear();
}
