# 0196: A company's account at another company is shown as one

**Status:** Accepted (2027-01-01). Adds to 0170.

## Context
Some companies collect their customers' deposits in an account at an exchange: Nexo's customers' Bitcoin went into an account at Kraken.
"Kraken" is wrong about whose customers paid in, and "Nexo" alone leaves out where the money lay and who can hold it.

## Decision
1. The name shown is **"Nexo's account at Kraken"**: on the map, in the answer, in the end's title, in reports and exports.
2. The label data says it in the role, which begins "<company>'s account at <other company>". The label's `entity` stays the company. Every rule
   compares `entity`; only what a person reads is `Label::shown` (`ct_core::entity`).
3. An address emptied into such an account is a deposit address of the company, not of the other one, and is titled so.
4. Of two equally sure labels of one address, the one that says so is shown: it says more than the company's bare name.

## Consequences
- A trace saved before this keeps the name it was saved with.
- On Bitcoin, what is *spent* together with such an address is the other company's (ADR-0195, point 5).
- A role in other words is shown as before, beside the name.
