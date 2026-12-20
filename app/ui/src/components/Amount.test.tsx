import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Amount } from "./bits";

describe("an amount on screen (review 5)", () => {
  const html = (units: string, decimals: number, symbol: string) => renderToStaticMarkup(<Amount units={units} asset={{ symbol, decimals }} />);
  const text = (h: string) => h.replace(/<[^>]+>/g, "");

  it("shows six decimals of an 18-decimal amount, a faint mark for the rest, the exact amount on hover and read out", () => {
    const h = html("30698518754452626717", 18, "ETH");
    expect(h).toContain('title="30.698518754452626717 ETH"');
    expect(h).toContain('30.698518<span class="zeros" aria-hidden="true">…</span><span class="sr-only">754452626717</span>');
    // An amount with nothing past the sixth decimal has no mark.
    const round = html("30698518000000000000", 18, "ETH");
    expect(text(round)).toBe("30.698518ETH");
    expect(round).not.toContain("title=");
  });

  it("leaves an amount of up to 8 decimals as before: only its trailing zeros faint", () => {
    expect(html("12345678", 8, "BTC")).toContain('0.12345678<span class="zeros"></span>');
    expect(html("1200000", 6, "USDT")).toContain('1.20<span class="zeros">0000</span>');
  });
});
