import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Amount } from "./bits";

describe("an amount on screen (review 5)", () => {
  const html = (units: string, decimals: number, symbol: string) => renderToStaticMarkup(<Amount units={units} asset={{ symbol, decimals }} />);
  const text = (h: string) => h.replace(/<[^>]+>/g, "");

  it("keeps every digit of an 18-decimal amount, the ones past the sixth faint", () => {
    const h = html("30698518754452626717", 18, "ETH");
    expect(text(h)).toBe("30.698518754452626717ETH");
    expect(h).toContain('30.698518<span class="zeros">754452626717</span>');
  });

  it("leaves an amount of up to 8 decimals as before: only its trailing zeros faint", () => {
    expect(html("12345678", 8, "BTC")).toContain('0.12345678<span class="zeros"></span>');
    expect(html("1200000", 6, "USDT")).toContain('1.20<span class="zeros">0000</span>');
  });
});
