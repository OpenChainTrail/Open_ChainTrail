import { expect, it } from "vitest";
import { addressPage } from "./addressTyped";

it("offers the page of an address typed as a transaction id, on its own chain", () => {
  expect(addressPage(" bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh ")).toBe("#/address/bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh");
  expect(addressPage("TFqKYwMTj38fodaYJ7cYnMcFDF7ds9xyUy", "ethereum")).toBe("#/tron/address/TFqKYwMTj38fodaYJ7cYnMcFDF7ds9xyUy");
  const evm = "0x57efff6c3ef1891662c04adfd0fb92aeda736456";
  expect(addressPage(evm)).toBe(`#/ethereum/address/${evm}`);
  expect(addressPage(evm, "base")).toBe(`#/base/address/${evm}`);
  expect(addressPage(evm, "tron")).toBe(`#/ethereum/address/${evm}`);
  expect(addressPage("a".repeat(64))).toBeNull();
  expect(addressPage("")).toBeNull();
});
