// The seeds of the documented cases the start page offers (`views/Home.tsx`): court and FBI
// cases, not the person's own payment. The Story says "your" money only of a trace that is not one
// of them (ADR-0089); `documented.test.ts` keeps this list and the start page's cards the same.

export const DOCUMENTED_SEEDS: ReadonlySet<string> = new Set([
  "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264",
  "3f036ff88bb851b57a1e28780dbce35a6457a8b57995c095b55b3b0cf48ba9fd",
  "7e5e0fe385dc7d1659b4cb091229ce697efb551faf26a036ea5d2a414617d3a8",
  "0x8de5a8ae18cc347467ee9729cfdc6d705a39dac10abb05d6c050f01cd3098e1b",
  "06c0bbde913f3e24d5ccdf4698c5ed04d6c2949c62badf0eae45523e7c820e23",
  "80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6",
]);

/** Whether a trace starts from one of the documented cases' transactions ("txid:vout" or
 * "hash → address (asset)" as the report writes its seed). */
export function isDocumentedCase(seed: string): boolean {
  const id = seed.split(/[:\s]/)[0]?.toLowerCase() ?? "";
  return DOCUMENTED_SEEDS.has(id);
}
