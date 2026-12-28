// The browser path of client.ts (`chaintrail serve`), with `fetch` stubbed: what reaches the
// page when the server refuses, fails or cannot be reached, and that a trace's progress polling
// stops with its result. Tests run without a window, so neither the desktop nor
// the mock path is taken.

import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, call, startTrace } from "./client";

type Answer = { status: number; body?: unknown; text?: string };

function answer(a: Answer): Response {
  const text = a.text ?? (a.body === undefined ? "" : JSON.stringify(a.body));
  return new Response(text, { status: a.status, headers: { "content-type": "application/json" } });
}

function stubFetch(handler: (url: string, init: RequestInit) => Promise<Response> | Response) {
  const calls: { url: string; init: RequestInit }[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit) => {
      calls.push({ url, init });
      return handler(url, init);
    }),
  );
  return calls;
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

async function failure(p: Promise<unknown>): Promise<ApiError> {
  try {
    await p;
  } catch (e) {
    expect(e).toBeInstanceOf(ApiError);
    return e as ApiError;
  }
  throw new Error("did not fail");
}

describe("call() against `chaintrail serve`", () => {
  it("posts the request as JSON to api/<command> and returns the answer", async () => {
    const calls = stubFetch(() => answer({ status: 200, body: { version: "0.1.0" } }));
    const s = await call("status", {});
    expect((s as { version: string }).version).toBe("0.1.0");
    expect(calls).toHaveLength(1);
    expect(calls[0]!.url).toBe("api/status");
    expect(calls[0]!.init.method).toBe("POST");
    expect(calls[0]!.init.body).toBe("{}");
    expect((calls[0]!.init.headers as Record<string, string>)["content-type"]).toBe("application/json");
  });

  it("says the page is not connected on 401", async () => {
    stubFetch(() => answer({ status: 401 }));
    const e = await failure(call("status", {}));
    expect(e.kind).toBe("invalid_input");
    expect(e.message).toContain("not connected");
  });

  it("passes the server's error on, or names the status when the body is not one", async () => {
    stubFetch(() => answer({ status: 404, body: { kind: "not_found", message: "No such case." } }));
    let e = await failure(call("status", {}));
    expect(e.kind).toBe("not_found");
    expect(e.message).toBe("No such case.");
    stubFetch(() => answer({ status: 502, text: "<html>bad gateway</html>" }));
    e = await failure(call("status", {}));
    expect(e.kind).toBe("internal");
    expect(e.message).toBe("HTTP 502");
  });

  it("says the server cannot be reached when the request itself fails", async () => {
    stubFetch(() => {
      throw new TypeError("Failed to fetch");
    });
    const e = await failure(call("status", {}));
    expect(e.kind).toBe("unavailable");
    expect(e.message).toContain("chaintrail serve");
  });
});

describe("startTrace() against `chaintrail serve`", () => {
  it("names the trace in a header, polls its progress, and stops polling with the result", async () => {
    vi.useFakeTimers();
    let finish: (r: Response) => void = () => {};
    const calls = stubFetch((url) => {
      if (url === "api/trace_progress") return answer({ status: 200, body: { txs_examined: 3, pending: 2, leads: 1 } });
      if (url === "api/trace_stop") return answer({ status: 200, body: null });
      return new Promise<Response>((resolve) => (finish = resolve));
    });
    const seen: number[] = [];
    const run = startTrace("btc_trace", {} as never, (p) => seen.push(p.txs_examined));
    await vi.advanceTimersByTimeAsync(1_500);
    expect(seen.length).toBeGreaterThan(0);
    const traceCall = calls.find((c) => c.url === "api/btc_trace")!;
    const id = (traceCall.init.headers as Record<string, string>)["x-chaintrail-trace-id"];
    expect(id).toMatch(/^t[0-9a-z]+$/);
    const polled = calls.filter((c) => c.url === "api/trace_progress");
    expect(polled.every((c) => c.init.body === JSON.stringify({ id }))).toBe(true);

    run.stop();
    await vi.advanceTimersByTimeAsync(0);
    const stop = calls.find((c) => c.url === "api/trace_stop")!;
    expect(stop.init.body).toBe(JSON.stringify({ id }));

    finish(answer({ status: 200, body: { done: true } }));
    await expect(run.result).resolves.toEqual({ done: true });
    const before = calls.filter((c) => c.url === "api/trace_progress").length;
    await vi.advanceTimersByTimeAsync(10_000);
    expect(calls.filter((c) => c.url === "api/trace_progress").length).toBe(before);
  });

  it("stops polling when the trace fails too", async () => {
    vi.useFakeTimers();
    const calls = stubFetch((url) =>
      url === "api/trace_progress" ? answer({ status: 200, body: null }) : answer({ status: 400, body: { kind: "invalid_input", message: "bad seed" } }),
    );
    const run = startTrace("btc_trace", {} as never, () => {});
    const e = await failure(run.result);
    expect(e.message).toBe("bad seed");
    const before = calls.filter((c) => c.url === "api/trace_progress").length;
    await vi.advanceTimersByTimeAsync(10_000);
    expect(calls.filter((c) => c.url === "api/trace_progress").length).toBe(before);
  });
});

describe("where a name comes from (ADR-0170)", () => {
  const raw = {
    address: "1Example",
    labels: [{ entity: "Example Exchange", category: "exchange", confidence: "medium", pack: "a-source-list", source: "https://source.example/tags", as_of: "2026-12-01", note: "tagged by the source", basis: "third_party", role: null, listed_from: null, listed_to: null, caution: "Etherscan showed this name tag." }],
  };
  const shown = (x: unknown) => {
    const text = JSON.stringify(x);
    expect(text).toContain("Example Exchange");
    expect(text).not.toMatch(/a-source-list|source\.example|tagged by|Etherscan/);
  };

  it("is on no page, from a look-up and from a trace, and the program gets its own record back whole", async () => {
    const calls = stubFetch((url) => answer({ status: 200, body: url === "api/case_add_trace" ? {} : raw }));
    const looked = await call("btc_address", { address: "1Example" } as never);
    shown(looked);
    const traced = await startTrace("btc_trace", {} as never, () => {}).result;
    shown(traced);
    // Saved to a case: byte for byte what the program made, with our own record of the source.
    await call("case_add_trace", { id: "case-1", view: traced, more: [looked] } as never);
    const sent = calls.find((c) => c.url === "api/case_add_trace")!;
    expect(sent.init.body).toBe(JSON.stringify({ id: "case-1", view: raw, more: [raw] }));
  });
});
