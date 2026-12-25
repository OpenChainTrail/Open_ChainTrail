# 0133: One key names its addresses on every chain

**Status:** Proposed (2026-12-25). It changes what people see, so it waits for the owner's word.

## Context
One private key makes one address on Ethereum and its rollups, one on Tron and several on Bitcoin, by fixed recipes. Whoever can pay out of one can pay
out of all of them. Services use this: the same key often runs their wallet on several chains, while a list of labels may know it on one chain only. The second
round of the project's linking study compared the names on both sides of one key: **759 of 759** pairs of a Bitcoin and an Ethereum or Tron address
carried the same company's name. Of the built-in labels, 46 addresses are labelled on both Tron and an Ethereum-type chain, and all 46 names agree.

## Decision
1. **A label of a service names the key's other addresses** (`label.same_key`, TRACING.md §3.7), where the address has no label of its own or only a Low one.
2. **The key must be shown, never assumed.** On Bitcoin a payment out of the address shows its key, and that key must make this very address. On an account chain the
   addresses have the same 20 bytes, and a transaction the account signed itself must be found: the same digits alone prove nothing, since a contract, or a
   Tron account handed to another key, can stand at such an address.
3. **How sure.** As the label it comes from. From Tron it is Medium at most: a Tron account can be handed to another key, and whether that one was is not looked at.
4. **What names nothing:** a key everybody knows (the first 1,048,576 private keys, keys made from famous phrases), a label of a crime, a private person's or a
   sanctioned person's label. A crime's label on one chain is a grave thing to say of an address on another, so it is shown only where its source put it.
5. **In a trace** the name counts wherever a label does and comes after the address's own label. Bitcoin needs no request more. On an account chain one request is made, and only where the
   same digits carry a service's label on another chain. An address whose own history shows a deposit address is still said to be one, since that says more. The end reads "Likely ‹service›", and is an inference with its evidence, never a label.
6. **"Verify facts"** reads who signed the transaction the name rests on by code of its own: on Tron it recovers the key from the signature, on the others Infura
   states the sender. On Bitcoin the keys shown were checked already (0132).
7. **On the address page** the name is marked as inferred, and "The same key also runs" lists the key's other addresses, labelled or not. On "Are these wallets connected?" two forms of
   one Bitcoin key are one group. The command line says it as "By key".

## Checked
- Tests: every recipe against published examples; a name in both directions; no name without a signature, for a contract, for a known key, for a crime; a replay
  gives the same trace; a recording made before this change replays as it did; a changed key or signer is refused by "Verify facts", on saved real answers.
- **Another proof of the names, on Ethereum.** Of 1,140 Tron deposit addresses drawn from 38 services' lists, the key of 17 is also in use on Ethereum (Gate, Pionex, XT.com). None had a label
  there. All 17 pay into a wallet on Ethereum that a label of the **same** company names, and this rule does not look at those payments.

Before and after, the same payments traced by the version before this change and by this one (2026-12-25):

| Chain | Before | After |
|---|---|---|
| Arbitrum One, payments to Paribu, Robinhood, CoinEx, Coinsbuy, BtcTurk and Shuffle.com | "Busy wallet, owner unknown", six times | "Likely" each company, Medium |
| Arbitrum One, three other payments | at rest | the same |
| Tron, 3,000 USDT traced back to a wallet of 3.5 million transactions | "Busy wallet, owner unknown" | "Likely BVNK (payment processor)", Medium |
| Bitcoin, 0.0388 BTC | "Busy wallet, owner unknown", a step later | "Likely XT.com (exchange)" |
| Bitcoin, 0.00099 BTC | Pionex, by the label of the next wallet | "Likely Pionex (exchange)", a step earlier |
| Ethereum, five payments to such addresses | the company | the same company; at one, all of the money, where 17% had read "at rest" |

"Verify facts" passed on the Arbitrum (CoinEx), Tron and first Bitcoin trace, live against the second sources.

The first run showed one step back: an address the deposit rule had called "Likely Gate.io (exchange): deposit address" read "Likely Gate (exchange)". So the address's own
history is asked first now (point 5), and a test holds it. Of 869 company wallets on Ethereum drawn from the built-in labels that have none on Arbitrum One, 108 are in use there; on
Tron it was 1 of 130. So the gain is largest on the rollups.

## Not decided here
- Services that use another key on each chain (OKX does for its deposit addresses): the rule says nothing about them.
- Wallets on different chains compared on "Are these wallets connected?": it still takes one chain at a time.
- A shared-signature address, which has several keys (0132 names those by a company's key), and taproot addresses with a script.
