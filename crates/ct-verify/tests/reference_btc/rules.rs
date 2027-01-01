//! The pure decisions of a Bitcoin trace, written from `docs/TRACING.md` §3 (exact rules)
//! alone: transaction kind, CoinJoin kinds and their change, Whirlpool Tx0, change guess,
//! the score card beside it (§3.2, §3.5), peel step, channel close, service shapes, busy address, the one-owner samples.
//!
//! Nothing here is taken from `ct-heuristics` or the engine; every rule quotes its section.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ct_core::{Address, AddressSummary, Confidence, ScriptType, SignatureKind, TxOutput, UtxoTx};

/// Defines [`Muts`]: one flag per mutation, `NONE`, and `ALL` with each flag alone and its name.
macro_rules! mutations {
    ($( $(#[doc = $doc:literal])* $field:ident => $name:literal, )*
    ) => {
        /// The mutations of the reference (ADR-0035 A.8): each turns one documented rule around
        /// (most at a boundary: one step past it, or a comparison made inclusive), so the
        /// comparison can show it notices.
        #[derive(Debug, Clone, Copy, Default)]
        pub struct Muts {
            $( $(#[doc = $doc])* pub $field: bool, )*
        }

        impl Muts {
            pub const NONE: Muts = Muts {
                $( $field: false, )*
            };
            pub const ALL: &'static [(&'static str, Muts)] = &[
                $( ($name, Muts { $field: true, ..Muts::NONE }), )*
            ];
        }
    };
}

mutations! {
    /// §2 "Order of work": a part that reaches a seed output is queued anyway (it joins the
    /// seed output's coin or is followed again).
    at_start_queued => "part reaching a seed output queued anyway",
    /// §2 "Order of work": the `at_start` lead takes the seed output's remembered route (hop
    /// 0), not the part's hops and path.
    at_start_remembered => "at_start lead with the seed output's own route",
    /// §2 "Several starts": the default minimum from the first start's amount, not the whole.
    starts_min_first => "default minimum from the first of several starts",
    /// §2 "Several starts": only the first start's seed outputs are exempt and give the start
    /// addresses.
    starts_first_addresses => "start addresses of the first of several starts only",
    /// The rounding remainder of a pro-rata split on the largest part instead of fees (§5).
    remainder_largest => "remainder on the largest part",
    /// Shares of T, not of min(T, W) (§5).
    uncapped => "uncapped share",
    /// §5 lower bound: other funds one sat fewer (W − min(S, W) − 1).
    bound_other_off => "lower bound with other funds off by one",
    /// The hop limit one later (`>` for `>=`).
    hop_off => "hop limit off by one",
    /// `<=` for `<` at the minimum.
    min_le => "<= for < at the minimum",
    /// A spend at the as-of block treated as later.
    asof_strict => "spend at the as-of block treated as later",
    /// The generic CoinJoin's equal-output count one higher (4 for 3).
    cj_threshold => "CoinJoin threshold off by one",
    /// Change detection without the address-reuse signal.
    change_no_reuse => "change detection without address reuse",
    /// One more peel-chain step than the allowance.
    peel_allowance => "peel-chain allowance off by one",
    /// §3.3a dormancy: an age of 90 days dormant (`>=` for `>`).
    dormant_ge => "dormancy at exactly 90 days",
    /// §3.3a dormancy: the age in seconds, not whole days rounded down.
    dormant_seconds => "dormancy age not rounded down to days",
    /// §3.3a dormancy: exactly half dormant holds (`>=` for "more than half").
    dormant_half => "dormancy at exactly half",
    /// §3.3a post-mix: one sample read is enough.
    postmix_one => "post-mix with one sample read",
    /// §3.3a post-mix: a Whirlpool Tx0 that meets a CoinJoin kind's rule counts.
    postmix_tx0 => "post-mix counting a Tx0",
    /// §3.3a post-mix: more than 60% (`>` for `>=`).
    postmix_gt => "post-mix above 60%",
    /// §3.3a regathering: the consolidation's own input addresses count as funders.
    regather_own => "regathering counting the consolidation's own addresses",
    /// §3.3a regathering: at least 4 funded (4 for 3).
    regather_four => "regathering needing 4",
    /// §3.3a regathering: at least 2 funded (2 for 3).
    regather_two => "regathering needing 2",
    /// §3.3 WabiSabi: 26 distinct input addresses (26 for 25).
    wabisabi_addrs => "WabiSabi needing 26 input addresses",
    /// §3.3 WabiSabi: more than 90% distinct (`>` for `>=`).
    wabisabi_distinct => "WabiSabi above 90% distinct",
    /// §3.3 Whirlpool-style: the outputs' places not compared.
    whirlpool_places => "Whirlpool without distinct outputs",
    /// §3.3 Whirlpool-style: inputs from 1 address enough (1 for 2).
    whirlpool_one_address => "Whirlpool from one input address",
    /// §3.3 chip split: inputs from 1 address enough (1 for 2).
    chip_one_address => "chip split from one input address",
    /// §3.3 generic: inputs from 1 address enough (1 for 2).
    generic_one_address => "generic from one input address",
    /// §3.3 chip split: at most two other outputs (2 for 1).
    chip_others => "chip split with two other outputs",
    /// §3.3 chip split: another output at e ÷ 10 allowed (`<=` for `<`).
    chip_tenth => "chip split remainder at a tenth",
    /// §3.3 generic: fewer than 6 inputs per equal output (`<` for `<=`).
    generic_per_input => "generic below 6 inputs per equal output",
    /// §3.3 CoinJoin change: only another input whose single match it is blocks an output.
    cj_change_single => "CoinJoin change blocked only by single matches",
    /// §3.3 CoinJoin change: an output at least as large as the input among its matches.
    cj_change_not_smaller => "CoinJoin change at least as large as its input",
    /// §3.4 peel step: the change more than 5 times the payment (`>` for `>=`).
    peel_ratio => "peel step above 5 times",
    /// §3.2: a Tx0 that meets a CoinJoin kind's rule gets a change guess.
    change_tx0 => "change guess on a Tx0 meeting a CoinJoin rule",
    /// §3.2 script type: inputs of unknown type left out instead of ruling it out.
    script_unknown => "script type ignoring unknown inputs",
    /// §3.2 round payment: 3 trailing zeros are round (3 for 4).
    round_three => "round from 3 trailing zeros",
    /// §3.2 round payment: 3 trailing zeros are not round (3 for 2).
    not_round_three => "not round up to 3 trailing zeros",
    /// §3.2 optimal change: an output equal to the smallest input (`<=` for `<`).
    optimal_le => "optimal change at the smallest input",
    /// §3.3 channel close: the first item not compared.
    close_word1 => "channel close without item 1",
    /// §3.3 channel close: the second item not compared.
    close_word2 => "channel close without item 2",
    /// §3.3 channel close: the fourth item not compared.
    close_word4 => "channel close without item 4",
    /// §3.3 channel close: the sixth item not compared.
    close_word6 => "channel close without item 6",
    /// §3.3 channel close: the seventh item not compared.
    close_word7 => "channel close without item 7",
    /// §3.3 force close by the locktime alone.
    force_lock => "force close by the locktime alone",
    /// §3.3 force close by the sequence alone.
    force_seq => "force close by the sequence alone",
    /// §3.3 witness items split at single spaces only (one or more spaces as a separator).
    close_spaces => "witness items split at spaces only",
    /// §3.3a batch payout: as many inputs as output addresses (`<=` for `<`).
    batch_le => "batch payout with as many inputs",
    /// §2 the start: a whole transaction's outputs of 0 sats are seed outputs.
    whole_zero => "whole transaction with 0-sat seed outputs",
    /// §3.3 mining payout: High above 50% (`>` for `>=`).
    mining_gt => "mining payout High above 50%",
    /// §2 the default minimum one sat higher.
    default_min_up => "default minimum one sat higher",
    /// §3.3 Tx0: High at the Samourai shutdown time (`<=` for `<`).
    samourai_le => "Tx0 High at the shutdown time",
    /// §2 the start: a burn traced back with the seed outputs' amount (0), not all outputs'.
    burn_zero => "burn traced back with amount 0",
    /// §2 "Two passes at the end": the last transaction not confirmed on the path named, not
    /// the first.
    unconf_last => "last unconfirmed transaction on the path named",
    /// §2 "Two passes at the end": every transaction not confirmed on the path named, not only
    /// the first (and, for an unconfirmed coin, its own).
    unconf_every => "every unconfirmed transaction on the path named",
    /// §2 "Two passes at the end": an unconfirmed coin's own transaction, the first not
    /// confirmed, named again by the pass (twice, not once).
    own_twice => "unconfirmed coin's own transaction named twice",
    /// §3.3a deposit forwarding: a delay of exactly 14 days not counted as swept within them
    /// (`<` for "at most").
    deposit_days_lt => "deposit sweep at exactly 14 days not counted",
    /// §3.3a deposit forwarding: at least 4 receipts (4 for 3).
    deposit_receipts_four => "deposit needing 4 receipts",
    /// §3.3a deposit forwarding: a page of 25 keeps its oldest block.
    deposit_full_keep => "deposit page keeping its oldest block",
    /// §3.3a deposit forwarding: more than 80% of spends co-spent (`>` for `>=`).
    deposit_co_gt => "deposit co-spent above 80%",
    /// §3.3b: any address spent with the coin, paid back to or not.
    own_any_input => "the wallet that spent the coin: by an input not paid back to",
    /// §3.3b: the activity's own level, not at most Medium.
    own_high => "the wallet that spent the coin: at the activity's level",
    /// §3.3b: a transaction several parties built counts as one wallet's.
    own_several => "the wallet that spent the coin: in a transaction several parties built",
    /// §3.5: a data output beginning with SHORD is no sign of a trade.
    own_order_none => "the wallet that spent the coin: an order trade taken for one wallet",
    /// §3.3b: an input address that gets back more than it put in as a sign of several parties.
    own_price => "the wallet that spent the coin: a larger payment back as a sale",
    /// §3.5 card: no points for the inputs' script type.
    card_type_none => "card: no points for the script type",
    /// §3.5 card: exactly three zeros count as four or more (-46 for -34).
    card_three_as_four => "card: three zeros at the points of four",
    /// §3.5 card: exactly four zeros count as three (-34 for -46).
    card_four_as_three => "card: four zeros at the points of three",
    /// §3.5 card: exactly two zeros count as three (-34 for none).
    card_two_as_three => "card: two zeros at the points of three",
    /// §3.5 card: no points for a value below the smallest input.
    card_below_none => "card: no points below the smallest input",
    /// §3.5 card: a value equal to the smallest input counts as below it.
    card_below_le => "card: the smallest input's own value as below it",
    /// §3.5 card: one point less for the last output (+7 for +8).
    card_last_seven => "card: last output at 7 points",
    /// §3.5 card: one point less for the script type (+5 for +6).
    card_type_five => "card: script type at 5 points",
    /// §3.5 card: one point nearer to none for three zeros (-33 for -34).
    card_three_33 => "card: three zeros at 33 points",
    /// §3.5 card: one point nearer to none for four zeros (-45 for -46).
    card_four_45 => "card: four zeros at 45 points",
    /// §3.5 card: one point less for a value below the smallest input (+32 for +33).
    card_below_32 => "card: below the smallest input at 32 points",
    /// §3.5 card: one point less for a new address (+17 for +18).
    card_new_17 => "card: a new address at 17 points",
    /// §3.5 card: one point nearer to none for another version (-32 for -33).
    card_version_32 => "card: another version at 32 points",
    /// §3.5 card: one point nearer to none for another lock-time habit (-35 for -36).
    card_lock_35 => "card: another lock-time habit at 35 points",
    /// §3.5 card: one point nearer to none for another sequence habit (-20 for -21).
    card_seq_20 => "card: another sequence habit at 20 points",
    /// §3.5 card: one point nearer to none for another signature habit (-27 for -28).
    card_sig_27 => "card: another signature habit at 27 points",
    /// §3.5 card: no points for a new address.
    card_new_none => "card: no points for a new address",
    /// §3.5 card: no points for a spend of another version.
    card_version_none => "card: no points for another version",
    /// §3.5 card: no points for a spend of another lock-time habit.
    card_lock_none => "card: no points for another lock-time habit",
    /// §3.5 card: a lock time 101 blocks below is not near the block (100 for 101).
    card_lock_100 => "card: lock time up to 100 below",
    /// §3.5 card: a lock time 102 blocks below is near the block (102 for 101).
    card_lock_102 => "card: lock time up to 102 below",
    /// §3.5 card: no points for a spend of another sequence habit.
    card_seq_none => "card: no points for another sequence habit",
    /// §3.5 card: no points for a spend of another signature habit.
    card_sig_none => "card: no points for another signature habit",
    /// §3.5 card: three DER signatures are enough (3 for 4).
    card_der_three => "card: three DER signatures as four",
    /// §3.2: the card names from a lead of 45 (45 for 46).
    card_lead_45 => "card: naming at a lead of 45",
    /// §3.2: the card names above a lead of 46 (`>` for `>=`).
    card_lead_gt => "card: naming above a lead of 46",
    /// §3.2: the card leans from a lead of 24 (24 for 25).
    card_lean_24 => "card: leaning at a lead of 24",
    /// §3.2: the card leans above a lead of 25 (`>` for `>=`).
    card_lean_gt => "card: leaning above a lead of 25",
    /// §3.2: a silent card leaves a Medium guess as it is.
    card_silent_medium => "card: silent, a Medium guess kept",
    /// §3.2: a silent card leaves a High guess as it is.
    card_silent_high => "card: silent, a High guess kept",
    /// §3.2: a leaning card leaves a High guess High.
    card_lean_high => "card: leaning, a High guess kept High",
    /// §3.2: a leaning card lifts a Low guess to Medium.
    card_lean_low => "card: leaning, a Low guess made Medium",
    /// §3.2: the output both name is Medium whatever the signals' level.
    card_named_medium => "card: the output both name at Medium only",
    /// §3.2: where the card names the other output, the signals' guess stands.
    card_other_ignored => "card: the other output named, the signals kept",
    /// §3.2: a used address is taken for a new one.
    card_used_new => "card: a used address as new",
    /// §3.2: another transaction in the same block never makes an address used.
    card_same_block => "card: same-block use of the address ignored",
    /// §3.2: a spend of this payment in its own block makes the address used.
    card_own_spend => "card: same-block spend of this payment as use",
    /// §3.2: the history page decides also where the address was paid exactly once.
    card_once_page => "card: an address paid once judged by its page",
    /// §3.2: 24 transactions are too many (24 for 25).
    card_busy_24 => "card: 24 transactions as not new",
    /// §3.2: 25 transactions are not too many (26 for 25).
    card_busy_26 => "card: 25 transactions read",
    /// §3.2: as of a block, a later spend is seen by the card.
    card_asof_ignored => "card: a spend after the as-of block seen",
    /// §3.2: an unconfirmed spend is seen by the card.
    card_unconfirmed_seen => "card: an unconfirmed spend seen",
    /// §3.2: what cannot be read is taken for unspent, or for a new address.
    card_unreadable_plain => "card: an unreadable fact as none",
    /// §3.2: any fact that cannot be read silences the card, also where the guess does not
    /// depend on it.
    card_reads_all => "card: silent for any unreadable fact",
    /// §3.5: transactions several parties built are asked about too.
    card_several => "card: asked of what several parties built",
    /// §3.5: a signature that leaves the other inputs open says nothing.
    card_open_none => "card: an open signature ignored",
    /// §3.5: a small coin handed on says nothing.
    card_handed_none => "card: a small coin handed on ignored",
    /// §3.5: a small coin handed on counts one block before the first inscription.
    card_handed_early => "card: a coin handed on at block 767,429",
    /// §3.5: a coin of 10,001 sats handed on counts.
    card_handed_more => "card: a coin of 10,001 sats handed on",
    /// §3.5: the deposit of two traders says nothing.
    card_traders_none => "card: two traders' deposit ignored",
    /// §3.5: two traders' deposit of any version.
    card_traders_version => "card: two traders' deposit of any version",
    /// §3.5: two traders' deposit with any lock time.
    card_traders_lock => "card: two traders' deposit with any lock time",
    /// §3.5: two traders' deposit with any sequence numbers.
    card_traders_sequence => "card: two traders' deposit with any sequence",
    /// §3.5: two traders' deposit from two input addresses or more.
    card_traders_more => "card: two traders' deposit from three addresses",
    /// §3.5: two traders' deposit with the script in either output.
    card_traders_second => "card: two traders' deposit in the second output",
    /// §3.2 and §2 "Limits limit requests too": spends read for the card count as known.
    card_spends_known => "card: its spends known to the trace",
    /// §3.5: one address alone can build a purchase (DISAGREEMENTS.md D7).
    card_one_payer => "card: a purchase by one input address",
    /// §3.5: two equal outputs with no change beside them are a CoinJoin (DISAGREEMENTS.md D8).
    card_two_equal => "card: two equal outputs without change as a CoinJoin",
    /// §2 "Labels during a trace": a label below the stop level ends a trace.
    label_any_confidence => "label: a low-confidence label ends a trace",
    /// §2: a perpetrator's label (scam) is an endpoint.
    label_scam => "label: a category that is no endpoint ends a trace",
    /// §2: a sanctioned person's label ends the trace like a sanctioned company's.
    label_person => "label: a sanctioned person's label ends a trace",
    /// §2: an address followed through by its label has its activity looked up.
    label_through_checked => "label: activity asked of an address followed through",
    /// §2: a small part at a labelled endpoint is a small branch.
    label_small_ignored => "label: a small part at a labelled end as a small branch",
    /// §2: the start address ends the trace at its own label.
    label_start_ends => "label: the start address ends at its label",
    /// §2: "at most Medium" of a lead at a label behind an unconfirmed transaction left out.
    label_unconfirmed => "label: an unconfirmed route leaves a label's lead as it is",
    /// §3.3b, §2: names compared with their letter case.
    label_letter_case => "label: names compared by letter case",
    /// §3.3b: two services named among the inputs do not cancel.
    own_two_names => "label: the wallet that spent the coin, two names do not cancel",
    /// §3.3b: a labelled input address names the wallet without a payment back to it.
    own_label_no_back => "label: the wallet that spent the coin, without a payment back",
    /// §3.3b: a sanctions list's label names the wallet, and counts as a service.
    own_label_sanction => "label: the wallet that spent the coin, by a sanctions label",
    /// §3.3b, no payment back: a start address among the inputs does not cancel.
    spent_start => "label: spent with a labelled address, a start address too",
    /// §3.3b, no payment back: the start address's own label hinders as any other.
    label_start_past => "label: a start's labels stop a trace asked to go past them",
    spent_start_label => "label: spent with a labelled address, the start's own label hinders",
    /// §3.3b, no payment back: a followed label on the coin's own address does not cancel.
    spent_own_through => "label: spent with a labelled address, from a perpetrator's own",
    /// §3.3b, no payment back: a mixer's, a pool's or a sanctions list's label names the wallet.
    spent_other_peoples => "label: spent with a mixer's or a listed address",
    /// §3.3b, no payment back: two services named do not cancel.
    spent_two_names => "label: spent with a labelled address, two names",
    /// §3.3b, no payment back: five outputs of one value do not cancel, six do.
    spent_six_equal => "label: spent with a labelled address, five equal outputs",
    /// §3.3b, no payment back: the label's own level, not at most Medium.
    spent_high => "label: spent with a labelled address, at the label's own level",
    /// §3.3b, no payment back: a transaction several parties built counts as one wallet's.
    spent_several => "label: spent with a labelled address, by several parties",
    /// §3.3b, no payment back: an input address that gets back more than it put in is no sign.
    spent_price => "label: spent with a labelled address, one paid more than it put in",
    /// §3.3b: the label's own level, not at most Medium.
    own_label_high => "label: the wallet that spent the coin, at the label's own level",
    /// §3.3b: a perpetrator's addresses at half of the inputs do not cancel.
    own_label_half => "label: the wallet that spent the coin, a perpetrator's own wallet",
    /// §2: a sweep is a perpetrator's own above half of its input addresses, not at half.
    label_half_gt => "label: a perpetrator's own sweep above half only",
    /// The next five are the readings first taken of DISAGREEMENTS.md D9 to D13. D9: a label
    /// without a name names nothing (it counts as a name of its own, one for all such labels).
    label_nameless_none => "label: one without a name not counted among names",
    /// D10: of equally certain names the first in input order (the last is taken).
    label_tie_first => "label: the first of equally certain names",
    /// D11: a sweep named by who received it backward too (forward only).
    label_payees_backward => "label: a sweep named by its receivers backward too",
    /// D12: an individual's or a forfeiture case's address not counted as such an address.
    label_forfeit_apart => "label: forfeiture and individuals not counted as a wallet's own",
    /// D13: a mining pool payout's title without the label on its inputs.
    label_mining_plain => "label: a mining pool payout not named",
    /// §2: a sanctions list's label names a sweep like any other.
    label_sanction_first => "label: a sweep named by a sanctions label before another",
    /// §2: one named payee among several names the sweep.
    label_one_payee => "label: a sweep named by one payee among several",
    /// §2 (ADR-0105): two labelled addresses beside the start are enough.
    label_start_two => "label: the start's own sweep named by two addresses",
    /// §2 (ADR-0105): four labelled addresses beside the start are needed.
    label_start_four => "label: the start's own sweep needing four addresses",
    /// §2 (ADR-0105): the start address's own label is one of the three.
    label_start_own => "label: the start's own label counted for its sweep",
    label_start_hinders => "label: the start's own label hinders the name of its sweep",
    /// §3.3a: a sanctioned person's address in a Low sweep raises nothing.
    label_person_low => "label: a sanctioned person's deposit in a small sweep followed",
    /// §3.3a: "This raising is forward only".
    label_person_back => "label: a sanctioned person's deposit raised backward too",
    /// §3.3a deposit forwarding: the label at its own level, not at most Medium.
    label_deposit_high => "label: a deposit address at the label's own level",
    /// §3.3a deposit forwarding: two services among the wallets the sweeps paid do not cancel.
    deposit_paid_two => "label: a deposit address named though its sweeps paid two services",
    /// §3.3a a busy address that hands everything on: not asked.
    handed_on_never => "label: a busy address that hands everything on stays without a name",
    /// The same: a payment out with a second output counts as handed on.
    handed_on_change => "label: a busy address named though a payment left change",
    /// The same: coins of other addresses beside its own do not hinder.
    handed_on_beside => "label: a busy address named though others' coins were spent with its own",
    /// The same: one payment to an account elsewhere is enough.
    handed_on_one => "label: a busy address named by one payment to an account elsewhere",
    /// The same: any label of the company counts as its account elsewhere.
    handed_on_any => "label: a busy address named by labels that are no accounts elsewhere",
    /// The same: an address paid without a label does not hinder.
    handed_on_some => "label: a busy address named though it also paid one without a label",
    /// §3.3a.
    busy_swept_never => "label: a busy address whose payments out are sweeps stays without a name",
    /// §3.3a.
    busy_swept_back => "label: a busy address named though a payment out paid it back",
    /// §3.3a.
    busy_swept_alone => "label: a busy address named though most payments out spend it alone",
    /// §3.3a.
    busy_swept_named => "label: a busy address named by whom it paid though the names beside it fall short",
    /// §3.3a deposit forwarding: no second page is read.
    deposit_one_page => "label: a deposit address nobody's first page names is not looked at further",
    /// §3.3a deposit forwarding: one payment to a wallet with a High label is enough.
    deposit_some_one => "label: a deposit address named by one payment to a wallet",
    /// §3.3a deposit forwarding: a Medium label on a wallet some payments went to is enough.
    deposit_some_medium => "label: a deposit address named by some payments to a wallet with a Medium label",
    /// §3.3a deposit forwarding: another's label of a lower level does not hinder.
    deposit_some_two => "label: a deposit address named though a payment went to another's address",
    /// §3.3a deposit forwarding: two labelled addresses spent with it are enough.
    deposit_beside_two => "label: a deposit address named by two addresses spent with it",
    /// §3.3a deposit forwarding: any share of the spends is enough.
    deposit_beside_few => "label: a deposit address named by fewer than half of its sweeps",
    /// §3.3a deposit forwarding: the spends may give two services.
    deposit_beside_names => "label: a deposit address named though its sweeps give two services",
    /// §3.8: nine noted payments are enough.
    vault_nine => "vault: told by nine noted payments",
    /// §3.8: a noted payment that spends another address too is passed over, not a sign against it.
    vault_beside => "vault: a noted payment that also spends another address passed over",
    /// §3.8: two orders name the network.
    vault_orders_two => "vault: named by two orders",
    /// §3.8: orders name the network with an account of the other among them.
    vault_orders_mixed => "vault: named by orders for both networks",
    /// §3.8: Maya named by orders only where none names a THORChain account.
    vault_maya_alone => "vault: Maya's orders with THORChain accounts among them name nothing",
    /// §3.8: an account of a test network counts as the network's.
    vault_test_network => "vault: a test network's accounts counted",
    /// §3.8: the block number a vault states names nothing.
    vault_clock_none => "vault: not named by the block number it states",
    /// §3.8: a block number further off names the network too.
    vault_clock_wide => "vault: named by a block number far from the network's",
    /// §3.8: a payment to or from a listed vault names nothing.
    vault_migrate_none => "label: a vault not named by a listed one",
    /// §3.8: of two signs that disagree, the listed vault's names the network.
    vault_disagree => "label: a vault named though its signs disagree",
    /// §3.4b: receivers of the first payment alone are counted.
    batches_alone => "batches: a run never counted together",
    /// §3.4b: the next payment may come any time later.
    batches_late => "batches: the next payment after more than 24 hours",
    /// §3.4b: the next payment may be put together otherwise.
    batches_habits => "batches: the next payment with another version, lock time or sequence",
    /// §3.4b: the largest output may be of a type no input had.
    batches_type => "batches: gone on at an output of another address type",
    /// §3.4b: the change that carries the run counts as a receiver.
    batches_change => "batches: the change counted as a receiver",
    /// §3.4b: a run with half or more equal amounts stops too.
    batches_equal => "batches: stopped though half the amounts are equal",
    /// §3.4b: a run to receivers of one address type stops too.
    batches_one_type => "batches: stopped though the receivers are of one address type",
    /// §3.4b: one payment more may be read.
    batches_nine => "batches: nine payments read past the first",
    /// §3.4b: a payment with four inputs can be in a run.
    batches_four_in => "batches: a payment of four inputs in a run",
    /// §3.4b: four addresses paid are enough.
    batches_four_out => "batches: a payment to four addresses in a run",
    /// §3.4b: a labelled wallet is not named.
    batches_no_name => "label: a run's wallet not named by its later coins",
    /// §3.4b: payments past the one that reaches 50 are not read for a name.
    batches_name_near => "label: a run's wallet named by the payments up to 50 people only",
    /// §3.4b: the payment that ends a run is not asked for a name.
    batches_end_none => "label: a run's wallet not named by the payment that ends the run",
    /// §3.4b: it is asked though the change held less than nine tenths.
    batches_end_small => "label: a run's wallet named by its end though the change was small",
    /// §2.
    label_account_spent => "label: a company's account at another one names the company where its coins are spent",
    /// §3.4b: it is asked however late it comes.
    batches_end_late => "label: a run's wallet named by its end after more than three days",
    /// §3.4b: it is asked though it is put together otherwise.
    batches_end_habits => "label: a run's wallet named by an end put together otherwise",
    /// §3.4b: it is asked though it has one output, or five equal ones.
    batches_end_outputs => "label: a run's wallet named by an end with one or five equal outputs",
    /// §3.4b: it is asked though several people built it.
    batches_end_several => "label: a run's wallet named by an end several people built",
    /// §3.4b: of two names the first is taken.
    batches_two_names => "label: a run's wallet named though its coins carry two names",
    /// §3.4c.
    home_none => "label: a wallet not named by where its change went",
    /// §3.4c.
    home_new_type => "label: change home: asked for a coin at an address of a newer type",
    /// §3.4c.
    home_four_in => "label: change home: asked for a payment of four coins",
    /// §3.4c.
    home_four_paid => "label: change home: asked for a payment to four addresses",
    /// §3.4c.
    home_one_out => "label: change home: a payment to one address in it",
    /// §3.4c.
    home_back => "label: change home: a payment that pays an address it spends from",
    /// §3.4c.
    home_labelled => "label: change home: asked though a spent address has a label",
    /// §3.4c.
    home_old_change => "label: change home: the change at an address of any type",
    /// §3.4c.
    home_late => "label: change home: the change spent after more than 48 hours",
    /// §3.4c.
    home_habits => "label: change home: the next payment put together otherwise",
    /// §3.4c.
    home_other_habits => "label: change home: another payer's payment put together otherwise",
    /// §3.4c.
    home_used => "label: change home: the change at an address used before",
    /// §3.4c.
    home_used_way => "label: change home: gone on from an address used before",
    /// §3.4c.
    home_thirteen => "label: change home: thirteen payments followed",
    /// §3.4c.
    home_two => "label: change home: two outputs gathered together",
    /// §3.4c.
    home_several => "label: change home: named by a payment several people built",
    /// §3.4c.
    home_any_type => "label: change home: named with no name on the deposit's type",
    /// §3.4c.
    home_two_names => "label: change home: named though a coin beside it carries another name",
    /// §3.4c.
    home_payer_name => "label: change home: named though another payer carries another name",
    /// §3.4c.
    home_alone => "label: change home: named with no other payer",
    /// §3.4c.
    home_old_coins => "label: change home: a payer from more than three days before counted",
    /// §3.4c.
    home_nine_read => "label: change home: nine other payers read",
    /// §3.4c.
    home_first => "label: change home: the lowest output first, not the earliest spent",
    /// §3.4c.
    home_type_way => "label: change home: gone on at an output of another type",
    /// §3.4c.
    home_reads => "label: change home: more than 120 answers read",
    /// §3.4c.
    home_moves_none => "label: change home: not asked where the coin is moved whole",
    /// §3.4c.
    home_moves_four => "label: change home: moved whole, then four addresses paid",
    /// §3.4c.
    home_moves_used => "label: change home: moved whole to an address used before",
    /// §3.4c.
    home_gathers_none => "label: change home: not asked where the coin is spent beside a change",
    /// §3.4c.
    home_gathers_four => "label: change home: spent beside the change of a payment to four addresses",
    /// §3.4c.
    home_gathers_habits => "label: change home: spent beside the change of a payment put together otherwise",
    /// §3.4c.
    home_gathers_type => "label: change home: spent beside the change of a payment from another address type",
    /// §3.4c.
    home_gathers_old => "label: change home: spent beside a change from more than three days before",
    /// §3.4c.
    home_gathers_used => "label: change home: spent beside a coin at an address used before",
    /// §3.4c.
    home_rounds_none => "label: change home: not asked where one address is paid a round amount",
    /// §3.4c.
    home_rounds_half => "label: change home: a whole number of 50,000 sats taken as round",
    /// §3.4c.
    home_rounds_rest => "label: change home: a rest that ends on two zeros taken as uneven",
    /// §3.4c.
    home_rounds_type => "label: change home: the uneven rest at an address of another type",
    /// §3.4c.
    home_rounds_seven => "label: change home: seven payments of a round amount in a row",
    /// §3.4c.
    home_rounds_both => "label: change home: named where the round amount is gathered too",
    /// §3.4c.
    home_rate_none => "label: change home: not asked where only the fee rate tells the change",
    /// §3.4c.
    home_rate_least => "label: change home: the fee rate asked at under 2 satoshis per virtual byte",
    /// §3.4c.
    home_rate_wide => "label: change home: fee rates five percent apart taken as the same",
    /// §3.4c.
    home_rate_two => "label: change home: the first of two outputs that go on at the same fee rate",
    /// §3.4c.
    home_rate_sweep => "label: change home: named by a gathering of more than 100 coins at the same fee rate",
}

/// §3.3 "Exact rules": the outputs that are not OP_RETURN, in output order.
pub fn spendable(tx: &UtxoTx) -> Vec<&TxOutput> {
    tx.outputs
        .iter()
        .filter(|o| o.script_type != ScriptType::OpReturn)
        .collect()
}

/// §3.3: "a value of at least 5,000 sats that is 2ⁿ, 3ⁿ, 2·3ⁿ, 10ⁿ, 2·10ⁿ or 5·10ⁿ".
pub fn standard_denomination(v: u64) -> bool {
    fn power_of(mut v: u64, b: u64) -> bool {
        if v == 0 {
            return false;
        }
        while v.is_multiple_of(b) {
            v /= b;
        }
        v == 1
    }
    v >= 5_000
        && (power_of(v, 2)
            || power_of(v, 3)
            || (v.is_multiple_of(2) && power_of(v / 2, 3))
            || power_of(v, 10)
            || (v.is_multiple_of(2) && power_of(v / 2, 10))
            || (v.is_multiple_of(5) && power_of(v / 5, 10)))
}

/// The value most of `values` have; of equally common values, the larger. With its count.
fn most_common(values: impl Iterator<Item = u64>) -> Option<(u64, usize)> {
    let mut counts: BTreeMap<u64, usize> = BTreeMap::new();
    for v in values {
        *counts.entry(v).or_default() += 1;
    }
    // BTreeMap iterates in increasing value: `>=` keeps the larger of equal counts.
    let mut best: Option<(u64, usize)> = None;
    for (v, n) in counts {
        if best.is_none_or(|(_, bn)| n >= bn) {
            best = Some((v, n));
        }
    }
    best
}

/// §3.3: "an input without an address counts as one of its own".
fn distinct_input_addresses(tx: &UtxoTx) -> usize {
    let set: HashSet<&Address> = tx
        .inputs
        .iter()
        .filter_map(|i| i.address.as_ref())
        .collect();
    set.len() + tx.inputs.iter().filter(|i| i.address.is_none()).count()
}

/// §3.3: "an output without an address is a place of its own".
fn distinct_places<'a>(outs: impl Iterator<Item = &'a TxOutput>) -> usize {
    let mut set = HashSet::new();
    let mut none = 0;
    for o in outs {
        match &o.address {
            Some(a) => {
                set.insert(a);
            }
            None => none += 1,
        }
    }
    set.len() + none
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CjKind {
    Whirlpool,
    WabiSabi,
    Chip,
    Generic,
}

impl CjKind {
    /// §2 exact rules, "‹kind›".
    pub fn name(self) -> &'static str {
        match self {
            CjKind::Whirlpool => "Whirlpool-style CoinJoin",
            CjKind::WabiSabi => "WabiSabi CoinJoin (Wasabi-style)",
            CjKind::Generic => "CoinJoin (equal-output pattern)",
            CjKind::Chip => "chip split (ChipMixer-style)",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Cj {
    pub kind: CjKind,
    pub level: Confidence,
    pub e: u64,
}

/// §3.3 "Exact rules": the four kinds, tried in order, the first that matches decides.
pub fn coinjoin(tx: &UtxoTx, m: &Muts) -> Option<Cj> {
    let outs = spendable(tx);
    if tx.is_coinbase() || tx.inputs.len() < 2 || outs.len() < 2 {
        return None;
    }
    let (e, count) = most_common(outs.iter().map(|o| o.value))?;
    let n_in = tx.inputs.len();
    let n_out = outs.len();
    let din = distinct_input_addresses(tx);
    let e_outs = || outs.iter().copied().filter(|o| o.value == e);
    // 1. Whirlpool-style.
    if (5..=8).contains(&n_in)
        && n_out == n_in
        && count == n_out
        && din >= if m.whirlpool_one_address { 1 } else { 2 }
        && (m.whirlpool_places || distinct_places(outs.iter().copied()) == n_out)
    {
        return Some(Cj {
            kind: CjKind::Whirlpool,
            level: Confidence::High,
            e,
        });
    }
    // 2. WabiSabi.
    let std = outs
        .iter()
        .filter(|o| standard_denomination(o.value))
        .count();
    let places = distinct_places(outs.iter().copied());
    if n_in >= 50
        && n_out >= 50
        && std * 2 >= n_out
        && din >= if m.wabisabi_addrs { 26 } else { 25 }
        && if m.wabisabi_distinct {
            places * 10 > n_out * 9
        } else {
            places * 10 >= n_out * 9
        }
    {
        return Some(Cj {
            kind: CjKind::WabiSabi,
            level: Confidence::High,
            e,
        });
    }
    // 3. Chip split.
    let chip_value = (0..=13).any(|k| e == 100_000u64 << k);
    if count >= 5
        && chip_value
        && n_out - count <= if m.chip_others { 2 } else { 1 }
        && outs.iter().filter(|o| o.value != e).all(|o| {
            if m.chip_tenth {
                o.value <= e / 10
            } else {
                o.value < e / 10
            }
        })
        && din >= if m.chip_one_address { 1 } else { 2 }
        && distinct_places(e_outs()) * 10 >= count * 9
    {
        return Some(Cj {
            kind: CjKind::Chip,
            level: Confidence::Medium,
            e,
        });
    }
    // 4. Generic.
    let min_equal = if m.cj_threshold { 4 } else { 3 };
    let mut counts: HashMap<u64, usize> = HashMap::new();
    for o in &outs {
        *counts.entry(o.value).or_default() += 1;
    }
    let mixed: usize = counts.values().filter(|&&n| n >= 2).sum();
    let e_places = distinct_places(e_outs());
    if count >= min_equal
        && e > 0
        && n_in >= count
        && if m.generic_per_input {
            n_in < 6 * count
        } else {
            n_in <= 6 * count
        }
        && din >= if m.generic_one_address { 1 } else { 2 }
        && n_out <= 2 * mixed + 1
        && e_places >= 3
        && e_places * 10 >= count * 9
    {
        return Some(Cj {
            kind: CjKind::Generic,
            level: if count >= 5 {
                Confidence::High
            } else {
                Confidence::Medium
            },
            e,
        });
    }
    None
}

/// §3.3 "Change in a CoinJoin", exactly: for each input, the position (in `tx.outputs`) of
/// the output paired with it as its change.
pub fn coinjoin_change(tx: &UtxoTx, cj: &Cj, m: &Muts) -> Vec<Option<usize>> {
    let mut pairs = vec![None; tx.inputs.len()];
    if cj.kind != CjKind::Generic {
        return pairs;
    }
    let mut counts: HashMap<u64, usize> = HashMap::new();
    for o in spendable(tx) {
        *counts.entry(o.value).or_default() += 1;
    }
    // "exactly one value is repeated (every other output value is unique)"
    if counts.values().filter(|&&n| n >= 2).count() != 1 {
        return pairs;
    }
    let e = cj.e;
    let tol = (e / 100).max(10_000);
    let candidates: Vec<usize> = tx
        .outputs
        .iter()
        .enumerate()
        .filter(|(_, o)| o.script_type != ScriptType::OpReturn && counts[&o.value] == 1)
        .map(|(p, _)| p)
        .collect();
    let matches: Vec<Vec<usize>> = tx
        .inputs
        .iter()
        .map(|i| {
            if i.value <= e {
                return Vec::new();
            }
            let target = i.value - e;
            // "within the tolerance of v − e (either side) and smaller than v"
            candidates
                .iter()
                .copied()
                .filter(|&p| tx.outputs[p].value.abs_diff(target) <= tol)
                .filter(|&p| m.cj_change_not_smaller || tx.outputs[p].value < i.value)
                .collect()
        })
        .collect();
    // How many inputs list each output among their matches ("whether or not it was that
    // input's only one").
    let mut listed: HashMap<usize, usize> = HashMap::new();
    for ms in matches
        .iter()
        .filter(|ms| !m.cj_change_single || ms.len() == 1)
    {
        for &p in ms {
            *listed.entry(p).or_default() += 1;
        }
    }
    for (i, ms) in matches.iter().enumerate() {
        if ms.len() == 1 && listed[&ms[0]] == 1 {
            pairs[i] = Some(ms[0]);
        }
    }
    pairs
}

#[derive(Debug, Clone, Copy)]
pub struct Tx0 {
    pub high: bool,
    pub pool: u64,
    pub premix: u64,
    pub n_premix: usize,
}

/// 24 April 2024, 00:00 UTC (§3.3).
pub const SAMOURAI_SHUT: u64 = 1_713_916_800;

/// §3.3 Whirlpool Tx0, "Exactly".
pub fn tx0(tx: &UtxoTx, m: &Muts) -> Option<Tx0> {
    if tx.is_coinbase() || tx.inputs.is_empty() {
        return None;
    }
    let op_returns = tx
        .outputs
        .iter()
        .filter(|o| o.script_type == ScriptType::OpReturn)
        .count();
    if op_returns != 1 {
        return None;
    }
    let others = spendable(tx);
    let (premix, count) = most_common(others.iter().map(|o| o.value))?;
    if count < 2 || others.len() - count > 3 {
        return None;
    }
    let pool = [100_000u64, 1_000_000, 5_000_000, 50_000_000]
        .into_iter()
        .find(|&p| premix > p && premix <= p + p * 5 / 100)?;
    let mut seen = HashSet::new();
    for o in others.iter().filter(|o| o.value == premix) {
        let a = o.address.as_ref()?;
        if !seen.insert(a) {
            return None;
        }
    }
    let fee = tx
        .outputs
        .iter()
        .any(|o| o.value == pool / 20 || o.value == pool / 40);
    let before = tx.block.as_ref().is_some_and(|b| {
        if m.samourai_le {
            b.time <= SAMOURAI_SHUT
        } else {
            b.time < SAMOURAI_SHUT
        }
    });
    Some(Tx0 {
        high: fee && before,
        pool,
        premix,
        n_premix: count,
    })
}

/// The pool in BTC without trailing zeros (§2 exact rules, Tx0 title).
pub fn pool_btc(pool: u64) -> String {
    let whole = pool / 100_000_000;
    let frac = pool % 100_000_000;
    if frac == 0 {
        return whole.to_string();
    }
    let f = format!("{frac:08}");
    format!("{whole}.{}", f.trim_end_matches('0'))
}

fn trailing_zeros(mut v: u64) -> u32 {
    if v == 0 {
        return 0;
    }
    let mut n = 0;
    while v.is_multiple_of(10) {
        v /= 10;
        n += 1;
    }
    n
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Signal {
    Reuse,
    Script,
    Round,
    Optimal,
}

/// §3.2 change guess: the output (its position in `tx.outputs`) and level, `None` when no
/// signal fires or the transaction gets no guess. The signals that fired come back too.
pub fn change_guess(tx: &UtxoTx, m: &Muts) -> Option<(usize, Confidence, Vec<Signal>)> {
    // "a Tx0 that also meets a CoinJoin kind's rule gets no guess"
    let exempt_tx0 = m.change_tx0 && tx0(tx, m).is_some();
    if tx.is_coinbase() || (coinjoin(tx, m).is_some() && !exempt_tx0) {
        return None;
    }
    let outs: Vec<usize> = tx
        .outputs
        .iter()
        .enumerate()
        .filter(|(_, o)| o.script_type != ScriptType::OpReturn)
        .map(|(p, _)| p)
        .collect();
    if outs.len() < 2 {
        return None;
    }
    let mut votes: Vec<(Signal, usize)> = Vec::new();
    let only = |ps: Vec<usize>| (ps.len() == 1).then(|| ps[0]);
    // Address reuse.
    if !m.change_no_reuse {
        let ins: HashSet<&Address> = tx
            .inputs
            .iter()
            .filter_map(|i| i.address.as_ref())
            .collect();
        let hit: Vec<usize> = outs
            .iter()
            .copied()
            .filter(|&p| {
                tx.outputs[p]
                    .address
                    .as_ref()
                    .is_some_and(|a| ins.contains(a))
            })
            .collect();
        if let Some(p) = only(hit) {
            votes.push((Signal::Reuse, p));
        }
    }
    // Script type: "every input's script type is known and the same".
    let typed: Vec<&ct_core::TxInput> = tx
        .inputs
        .iter()
        .filter(|i| !m.script_unknown || i.script_type.is_some())
        .collect();
    let first = typed.first().and_then(|i| i.script_type.clone());
    if let Some(st) = first
        && typed.iter().all(|i| i.script_type.as_ref() == Some(&st))
    {
        let hit: Vec<usize> = outs
            .iter()
            .copied()
            .filter(|&p| tx.outputs[p].script_type == st)
            .collect();
        if let Some(p) = only(hit) {
            votes.push((Signal::Script, p));
        }
    }
    // Round payment.
    let not_round_max = if m.not_round_three { 3 } else { 2 };
    let round_min = if m.round_three { 3 } else { 4 };
    let not_round: Vec<usize> = outs
        .iter()
        .copied()
        .filter(|&p| trailing_zeros(tx.outputs[p].value) <= not_round_max)
        .collect();
    let round =
        |p: usize| tx.outputs[p].value > 0 && trailing_zeros(tx.outputs[p].value) >= round_min;
    if not_round.len() == 1 && outs.iter().all(|&p| p == not_round[0] || round(p)) {
        votes.push((Signal::Round, not_round[0]));
    }
    // Optimal change.
    if tx.inputs.len() >= 2 {
        let smallest = tx.inputs.iter().map(|i| i.value).min().unwrap_or(0);
        let hit: Vec<usize> = outs
            .iter()
            .copied()
            .filter(|&p| {
                if m.optimal_le {
                    tx.outputs[p].value <= smallest
                } else {
                    tx.outputs[p].value < smallest
                }
            })
            .collect();
        if let Some(p) = only(hit) {
            votes.push((Signal::Optimal, p));
        }
    }
    let (_, p) = *votes.first()?;
    let signals: Vec<Signal> = votes.iter().map(|v| v.0).collect();
    if votes.iter().any(|v| v.1 != p) {
        return Some((p, Confidence::Low, signals));
    }
    let has = |s: Signal| signals.contains(&s);
    let level = if has(Signal::Reuse)
        || (has(Signal::Script) && (has(Signal::Round) || has(Signal::Optimal)))
    {
        Confidence::High
    } else if has(Signal::Script) || has(Signal::Round) {
        Confidence::Medium
    } else {
        Confidence::Low
    };
    Some((p, level, signals))
}

/// The change guess used by a trace: Medium or more (§3.2).
pub fn change(tx: &UtxoTx, m: &Muts) -> Option<(usize, Confidence)> {
    change_guess(tx, m)
        .filter(|g| g.1 >= Confidence::Medium)
        .map(|g| (g.0, g.1))
}

/// §3.4 `is_peel_step` with the change the signals alone find.
pub fn peel_step(tx: &UtxoTx, m: &Muts) -> Option<usize> {
    peel_step_of(tx, change(tx, m).map(|c| c.0), m)
}

/// §3.4 `is_peel_step`, exactly: the change output's position, `change` being the output the
/// guess of §3.2 names at Medium or more.
pub fn peel_step_of(tx: &UtxoTx, change: Option<usize>, m: &Muts) -> Option<usize> {
    if tx.inputs.len() > 2 {
        return None;
    }
    let outs: Vec<usize> = tx
        .outputs
        .iter()
        .enumerate()
        .filter(|(_, o)| o.script_type != ScriptType::OpReturn)
        .map(|(p, _)| p)
        .collect();
    if outs.len() != 2 {
        return None;
    }
    let c = change?;
    let other = if outs[0] == c { outs[1] } else { outs[0] };
    let (change, pay) = (tx.outputs[c].value as u128, tx.outputs[other].value as u128);
    let peel = if m.peel_ratio {
        change > 5 * pay
    } else {
        change >= 5 * pay
    };
    peel.then_some(c)
}

// ---- §3.2 "The score card beside these signals", with the card of §3.5 ----

/// What the signals or the card settle: an output's position and a level.
pub type Guess = Option<(usize, Confidence)>;

/// §3.5 "Transactions several parties build", for a transaction with exactly two outputs, to
/// two different addresses, neither an input's, every input's address known (the only ones the
/// card is asked of). What needs more outputs, or an output at an input's address, cannot be:
/// §3.3's kinds (3 equal outputs or more), the CoinJoin of two people with several coins (4
/// outputs), an input address that gets back more than it put in, the handed-on coin over
/// 10,000 sats (3 outputs with a value), the traders' deposit in a P2SH script (an OP_RETURN
/// beside it).
pub fn several_parties(tx: &UtxoTx, m: &Muts) -> Option<&'static str> {
    let mut put_in: BTreeMap<&str, u64> = BTreeMap::new();
    for i in &tx.inputs {
        if let Some(a) = &i.address {
            *put_in.entry(a.as_str()).or_default() += i.value;
        }
    }
    let [a, b] = tx.outputs.as_slice() else {
        return None;
    };
    // "as many equal outputs, each to an address of its own, as input addresses, and beside
    // them only each input address's own change ... (an address with no more than the fee left
    // may have none), at least one of them with such change": with two equal outputs alone there
    // is none, so only the mutation takes them.
    let fee = tx.total_in().saturating_sub(tx.total_out());
    let equal = m.card_two_equal
        && a.value == b.value
        && put_in.len() == 2
        && put_in
            .values()
            .all(|v| v.checked_sub(a.value).is_some_and(|left| left <= fee));
    // "with two input addresses or more": "an input with a signature that leaves the other
    // inputs open".
    let payers = put_in.len() > 1 || m.card_one_payer;
    let open =
        payers && !m.card_open_none && tx.inputs.iter().any(|i| i.signed_alone == Some(true));
    // "from block 767,430 ..., by a coin of at most 10,000 sats from one input address handed
    // on at exactly its own value to another address".
    let first = if m.card_handed_early {
        767_429
    } else {
        767_430
    };
    let most = if m.card_handed_more { 10_001 } else { 10_000 };
    let handed_on = payers
        && !m.card_handed_none
        && tx.block.as_ref().is_some_and(|k| k.height >= first)
        && tx.inputs.iter().any(|i| {
            i.value <= most
                && tx
                    .outputs
                    .iter()
                    .any(|o| o.value == i.value && o.address != i.address)
        });
    // "exactly two input addresses, version 1, lock time 0 and every sequence number final, and
    // the first output that can be spent a P2WSH script, ... with at most one other such output".
    let script = |o: &TxOutput| o.script_type == ScriptType::P2wsh;
    let traders = !m.card_traders_none
        && (put_in.len() == 2 || (m.card_traders_more && put_in.len() > 2))
        && (tx.version == 1 || m.card_traders_version)
        && (tx.locktime == 0 || m.card_traders_lock)
        && (tx.inputs.iter().all(|i| i.sequence == u32::MAX) || m.card_traders_sequence)
        && (script(a) || (m.card_traders_second && script(b)));
    [
        (equal, "card: not asked, a CoinJoin of two"),
        (open, "card: not asked, a signature leaving inputs open"),
        (handed_on, "card: not asked, a small coin handed on"),
        (traders, "card: not asked, two traders' deposit"),
    ]
    .into_iter()
    .find_map(|(holds, why)| holds.then_some(why))
}

/// §3.5: "an input address that gets back more than it put in".
pub fn gets_back_more(tx: &UtxoTx) -> bool {
    let sum = |a: &Address, parts: Vec<(&Option<Address>, u64)>| -> u64 {
        let own = parts.into_iter().filter(|(b, _)| b.as_ref() == Some(a));
        own.map(|(_, v)| v).sum()
    };
    tx.inputs
        .iter()
        .filter_map(|i| i.address.as_ref())
        .any(|a| {
            let put = sum(a, tx.inputs.iter().map(|i| (&i.address, i.value)).collect());
            let got = sum(
                a,
                tx.outputs.iter().map(|o| (&o.address, o.value)).collect(),
            );
            got > put
        })
}

/// §3.5 "Transactions several parties build", whole: any number of outputs, paid back or not.
/// Without "an input address that gets back more than it put in", which §3.3b leaves out (only
/// the mutation takes it). §3.3's kinds are the caller's: they are no ordinary transactions.
pub fn built_by_several(tx: &UtxoTx, m: &Muts) -> Option<&'static str> {
    let mut brought: BTreeMap<&str, u64> = BTreeMap::new();
    for i in &tx.inputs {
        if let Some(a) = &i.address {
            *brought.entry(a.as_str()).or_default() += i.value;
        }
    }
    if brought.len() < 2 {
        return None;
    }
    let known = tx.inputs.iter().all(|i| i.address.is_some());
    let fee = tx.total_in().saturating_sub(tx.total_out());
    let paying: Vec<&TxOutput> = tx.outputs.iter().filter(|o| o.value > 0).collect();
    let within = |had: u64, took: u64| had >= took && had - took <= fee;

    if tx.inputs.iter().any(|i| i.signed_alone == Some(true)) {
        return Some("own wallet: a signature leaving inputs open");
    }

    // "by a data output (OP_RETURN) whose data begins with SHORD": the bytes after 6a and the
    // push, which is one length byte, or 4c with one, or 4d with two.
    let order = |script: &str| {
        script.strip_prefix("6a").is_some_and(|push| {
            let length = match &push[..push.len().min(2)] {
                "4c" => 4,
                "4d" => 6,
                _ => 2,
            };
            push.char_indices()
                .skip(length)
                .map(|(_, c)| c)
                .take(10)
                .eq("53484f5244".chars())
        })
    };
    if !m.own_order_none && tx.outputs.iter().any(|o| order(&o.script_pubkey)) {
        return Some("own wallet: an order taken by a buyer");
    }

    // "exactly two input addresses, version 1, lock time 0 and every sequence number final, and
    // the first output that can be spent a P2WSH script, or a P2SH one where an OP_RETURN of 32
    // bytes stands beside it, with at most one other such output".
    let spendable: Vec<&TxOutput> = tx
        .outputs
        .iter()
        .filter(|o| o.script_type != ScriptType::OpReturn)
        .collect();
    let hash = tx
        .outputs
        .iter()
        .any(|o| o.script_pubkey.len() == 2 * 34 && o.script_pubkey.starts_with("6a20"));
    let script = spendable.first().is_some_and(|o| {
        o.script_type == ScriptType::P2wsh || (o.script_type == ScriptType::P2sh && hash)
    });
    if known
        && brought.len() == 2
        && tx.version == 1
        && tx.locktime == 0
        && tx.inputs.iter().all(|i| i.sequence == u32::MAX)
        && script
        && spendable.len() <= 2
    {
        return Some("own wallet: two traders' deposit");
    }

    // "as many equal outputs, each to an address of its own, as input addresses, and beside
    // them only each input address's own change".
    let mut had: Vec<u64> = brought.values().copied().collect();
    had.sort_unstable();
    let shared = paying.iter().map(|o| o.value).find(|v| {
        let to: Vec<_> = paying.iter().filter(|o| o.value == *v).collect();
        let places: BTreeSet<_> = to
            .iter()
            .map(|o| match &o.address {
                Some(a) => a.to_string(),
                None => format!("#{}", o.index),
            })
            .collect();
        to.len() == brought.len() && places.len() == brought.len()
    });
    if let Some(v) = shared.filter(|v| known && had[0] >= *v) {
        let mut change: Vec<u64> = paying.iter().map(|o| o.value).filter(|x| *x != v).collect();
        change.sort_unstable();
        let own = change.len() <= had.len() && {
            let (none, some) = had.split_at(had.len() - change.len());
            none.iter().all(|h| within(*h, v))
                && some.iter().zip(&change).all(|(h, c)| within(*h, v + c))
        };
        if own && !change.is_empty() {
            return Some("own wallet: a small CoinJoin");
        }
    }

    // "two equal outputs to separate addresses, exactly two others, and at most 12 input
    // addresses that can be shared out so that each side's coins make one of each".
    if known && had.len() <= 12 && paying.len() == 4 {
        let all: u64 = had.iter().sum();
        let pairs = [
            (0, 1, 2, 3),
            (0, 2, 1, 3),
            (0, 3, 1, 2),
            (1, 2, 0, 3),
            (1, 3, 0, 2),
            (2, 3, 0, 1),
        ];
        let two = pairs.iter().any(|&(e, f, c, d)| {
            paying[e].value == paying[f].value
                && paying[e].address != paying[f].address
                && (1..(1usize << had.len()) - 1).any(|side| {
                    let one: u64 = (0..had.len())
                        .filter(|k| side & (1 << k) != 0)
                        .map(|k| had[k])
                        .sum();
                    within(one, paying[e].value + paying[c].value)
                        && within(all - one, paying[e].value + paying[d].value)
                })
        });
        if two {
            return Some("own wallet: a CoinJoin of two");
        }
    }

    // "from block 767,430 ..., by a coin of at most 10,000 sats from one input address handed on
    // at exactly its own value to another address, or a larger one where the transaction has at
    // least 3 outputs with a value".
    let since = tx.block.as_ref().is_none_or(|b| b.height >= 767_430);
    let handed_on = tx.inputs.iter().any(|i| {
        i.address.is_some()
            && (i.value <= 10_000 || paying.len() >= 3)
            && tx
                .outputs
                .iter()
                .any(|o| o.address.is_some() && o.address != i.address && o.value == i.value)
    });
    if since && handed_on {
        return Some("own wallet: a coin handed on");
    }

    let more = tx
        .inputs
        .iter()
        .filter_map(|i| i.address.as_ref())
        .any(|a| {
            let back: u64 = tx
                .outputs
                .iter()
                .filter(|o| o.address.as_ref() == Some(a))
                .map(|o| o.value)
                .sum();
            back > brought[a.as_str()]
        });
    (m.own_price && more).then_some("own wallet: paid more than it put in")
}

/// §3.2: "asked only of a confirmed payment with exactly two outputs in all (an OP_RETURN counts
/// as one), to two different addresses, neither an input's, with every input's address known,
/// that no several parties built (§3.5) and that is not newly mined".
pub fn card_asked(tx: &UtxoTx, m: &Muts) -> bool {
    let [a, b] = tx.outputs.as_slice() else {
        return false;
    };
    let (Some(a), Some(b)) = (&a.address, &b.address) else {
        return false;
    };
    tx.block.is_some()
        && !tx.is_coinbase()
        && a != b
        && tx
            .inputs
            .iter()
            .all(|i| i.address.as_ref().is_some_and(|x| x != a && x != b))
        && (m.card_several || several_parties(tx, m).is_none())
}

/// §3.5 the card's table: the points an output gets for what the payment itself shows (all rows
/// but the new address and the four of the spend).
pub fn card_payment_points(tx: &UtxoTx, p: usize, m: &Muts) -> i32 {
    let o = &tx.outputs[p];
    let mut points = 0;
    // "the same script type as every input": an input of unknown type is not shown to be.
    if !m.card_type_none
        && tx
            .inputs
            .iter()
            .all(|i| i.script_type.as_ref() == Some(&o.script_type))
    {
        points += if m.card_type_five { 5 } else { 6 };
    }
    // "its value in sats ends in exactly three zeros / in four or more".
    points -= match trailing_zeros(o.value) {
        2 if m.card_two_as_three => 34,
        3 if m.card_three_as_four => 46,
        3 if m.card_three_33 => 33,
        3 => 34,
        4 if m.card_four_as_three => 34,
        n if n >= 4 && m.card_four_45 => 45,
        n if n >= 4 => 46,
        _ => 0,
    };
    // "two or more inputs, and its value is below the smallest".
    let smallest = tx.inputs.iter().map(|i| i.value).min().unwrap_or(0);
    let below = o.value < smallest || (m.card_below_le && o.value == smallest);
    if tx.inputs.len() >= 2 && below && !m.card_below_none {
        points += if m.card_below_32 { 32 } else { 33 };
    }
    // "it is the last output".
    if p + 1 == tx.outputs.len() {
        points += if m.card_last_seven { 7 } else { 8 };
    }
    points
}

/// The habits of one transaction (§3.5, the card's last four rows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lock {
    None,
    NearBlock,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sequence {
    Final,
    FinalLessOne,
    FinalLessTwo,
    Zero,
    AnotherValue,
    Mixed,
}

/// "none, the block's height or up to 101 below it, anything else".
pub fn lock_habit(tx: &UtxoTx, m: &Muts) -> Lock {
    let depth = if m.card_lock_100 {
        100
    } else if m.card_lock_102 {
        102
    } else {
        101
    };
    let lock = u64::from(tx.locktime);
    match &tx.block {
        _ if lock == 0 => Lock::None,
        Some(b) if lock <= b.height && lock + depth >= b.height => Lock::NearBlock,
        _ => Lock::Other,
    }
}

/// "all ffffffff, all fffffffe, all fffffffd, all 0, all another value, mixed".
pub fn sequence_habit(tx: &UtxoTx) -> Sequence {
    let first = tx.inputs.first().map_or(0, |i| i.sequence);
    if tx.inputs.iter().any(|i| i.sequence != first) {
        return Sequence::Mixed;
    }
    match first {
        0xffff_ffff => Sequence::Final,
        0xffff_fffe => Sequence::FinalLessOne,
        0xffff_fffd => Sequence::FinalLessTwo,
        0 => Sequence::Zero,
        _ => Sequence::AnotherValue,
    }
}

/// "one of the two holds a DER signature with a 33-byte R, the other at least four DER
/// signatures and none such": whether `tx` is the first kind, and whether the second.
fn signature_habit(tx: &UtxoTx, m: &Muts) -> (bool, bool) {
    let count = |k| tx.inputs.iter().filter(|i| i.signature == Some(k)).count();
    let long = count(SignatureKind::DerLong) > 0;
    let enough = if m.card_der_three { 3 } else { 4 };
    (long, !long && count(SignatureKind::Der) >= enough)
}

/// Which of the four habit rows hold between a payment and what spent an output of it.
pub fn other_habits(pay: &UtxoTx, by: &UtxoTx, m: &Muts) -> [bool; 4] {
    let (p, s) = (signature_habit(pay, m), signature_habit(by, m));
    [
        pay.version != by.version,
        lock_habit(pay, m) != lock_habit(by, m),
        sequence_habit(pay) != sequence_habit(by),
        (p.0 && s.1) || (p.1 && s.0),
    ]
}

/// The points of the four habit rows.
pub fn habit_points(rows: [bool; 4], m: &Muts) -> i32 {
    let points = [
        -33 + i32::from(m.card_version_32),
        -36 + i32::from(m.card_lock_35),
        -21 + i32::from(m.card_seq_20),
        -28 + i32::from(m.card_sig_27),
    ];
    let left_out = [
        m.card_version_none,
        m.card_lock_none,
        m.card_seq_none,
        m.card_sig_none,
    ];
    rows.iter()
        .zip(left_out)
        .zip(points)
        .filter_map(|((on, out), p)| (*on && !out).then_some(p))
        .sum()
}

/// Every sum the four habit rows can come to for a spend of `pay` not read yet: any of the
/// first three, the signature row only where the payment's own signatures allow it.
pub fn possible_habit_points(pay: &UtxoTx, m: &Muts) -> Vec<i32> {
    let (long, enough) = signature_habit(pay, m);
    let mut v: Vec<i32> = (0..16u8)
        .filter(|b| b & 8 == 0 || long || enough)
        .map(|b| habit_points([b & 1 != 0, b & 2 != 0, b & 4 != 0, b & 8 != 0], m))
        .collect();
    v.sort();
    v.dedup();
    v
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Card {
    /// Names this output as the change.
    Names(usize),
    /// Silent, but leads by 25 or more for this output, at a new address.
    Leans(usize),
    Silent,
}

/// The lead of the output with more points, a new address's points included, and that output;
/// of equal ones nobody leads.
pub fn card_lead(points: [i32; 2], new: [bool; 2], m: &Muts) -> Option<(usize, i32)> {
    let for_new = if m.card_new_none {
        0
    } else if m.card_new_17 {
        17
    } else {
        18
    };
    let of = |p: usize| points[p] + if new[p] { for_new } else { 0 };
    match of(0) - of(1) {
        0 => None,
        d if d > 0 => Some((0, d)),
        d => Some((1, -d)),
    }
}

/// §3.5: "The output that leads by 46 points or more is the change, where its address was never
/// used before"; §3.2: "leads by 25 or more ..., at a new address".
pub fn card(points: [i32; 2], new: [bool; 2], m: &Muts) -> Card {
    let Some((p, lead)) = card_lead(points, new, m) else {
        return Card::Silent;
    };
    let names = if m.card_lead_45 {
        lead >= 45
    } else if m.card_lead_gt {
        lead > 46
    } else {
        lead >= 46
    };
    let leans = if m.card_lean_24 {
        lead >= 24
    } else if m.card_lean_gt {
        lead > 25
    } else {
        lead >= 25
    };
    match (new[p], names, leans) {
        (true, true, _) => Card::Names(p),
        (true, false, true) => Card::Leans(p),
        _ => Card::Silent,
    }
}

/// §3.2's table: the guess used (Medium or more; Low is not used), from the signals' guess at
/// any level and the card.
pub fn guess_used(signals: Guess, card: Card, m: &Muts) -> Guess {
    let used = signals.filter(|g| g.1 >= Confidence::Medium);
    match (card, signals) {
        (Card::Names(p), Some((s, level))) if s == p => Some((
            p,
            if m.card_named_medium {
                Confidence::Medium
            } else {
                level.max(Confidence::Medium)
            },
        )),
        (Card::Names(_), _) if m.card_other_ignored && used.is_some() => used,
        (Card::Names(p), _) => Some((p, Confidence::Medium)),
        (Card::Leans(p), Some((s, level))) if s == p => match level {
            Confidence::High | Confidence::Certain if m.card_lean_high => used,
            Confidence::Low if !m.card_lean_low => None,
            _ => Some((p, Confidence::Medium)),
        },
        _ if m.card_silent_medium => used.filter(|g| g.1 == Confidence::Medium),
        _ if m.card_silent_high => used.filter(|g| g.1 > Confidence::Medium),
        _ => None,
    }
}

/// §3.2 "Its address is new", from the first page of its history (where the counts did not
/// decide): "not new where another transaction there is in an earlier block, or in the same
/// block and does not spend an output of this payment", told by `by`, what spent the two.
/// `None`: one that cannot be read could still tell.
pub fn page_says_new(
    pay: &UtxoTx,
    page: &[UtxoTx],
    by: &[Result<Option<String>, ()>; 2],
    m: &Muts,
) -> Option<bool> {
    let height = |t: &UtxoTx| t.block.as_ref().map(|b| b.height);
    let at = height(pay)?;
    let others = || page.iter().filter(|t| t.txid != pay.txid);
    if m.card_used_new {
        return Some(true);
    }
    if others().any(|t| height(t).is_some_and(|h| h < at)) {
        return Some(false);
    }
    let spends_it = |t: &UtxoTx| by.iter().any(|b| b == &Ok(Some(t.txid.clone())));
    let mut beside = others().filter(|t| height(t) == Some(at));
    let all_after = m.card_same_block || beside.all(|t| !m.card_own_spend && spends_it(t));
    let told = by.iter().all(Result::is_ok);
    (all_after || told).then_some(all_after)
}

/// The items of a witness script as §3.3 "Lightning channels" reads it: "separated by runs of
/// whitespace (one or more whitespace characters in a row, as Unicode counts them ... make one
/// separator; whitespace at the start or the end is ignored, so no item is ever empty)".
pub fn script_items<'a>(ws: &'a str, m: &Muts) -> Vec<&'a str> {
    if m.close_spaces {
        ws.split(' ').filter(|s| !s.is_empty()).collect()
    } else {
        ws.split_whitespace().collect()
    }
}

/// §3.3 Lightning channels, exactly: the first, second, fourth, sixth and seventh of the seven
/// items are exactly those words; "the two ‹key› items (the third and the fifth) are not
/// examined at all, whatever their length or characters".
pub fn channel_close(tx: &UtxoTx, m: &Muts) -> bool {
    if tx.inputs.len() != 1 {
        return false;
    }
    let i = &tx.inputs[0];
    let Some(ws) = &i.witness_script else {
        return false;
    };
    let items = script_items(ws, m);
    let two_of_two = items.len() == 7
        && (m.close_word1 || items[0] == "OP_PUSHNUM_2")
        && (m.close_word2 || items[1] == "OP_PUSHBYTES_33")
        && (m.close_word4 || items[3] == "OP_PUSHBYTES_33")
        && (m.close_word6 || items[5] == "OP_PUSHNUM_2")
        && (m.close_word7 || items[6] == "OP_CHECKMULTISIG");
    if !two_of_two {
        return false;
    }
    let (lock, seq) = (tx.locktime >> 24 == 0x20, i.sequence >> 24 == 0x80);
    let force = if m.force_lock {
        lock
    } else if m.force_seq {
        seq
    } else {
        lock && seq
    };
    force || spendable(tx).len() <= 2
}

#[derive(Debug, Clone, Copy)]
pub enum Shape {
    /// `n` distinct input addresses, `recipients` recipients.
    Consolidation {
        n: usize,
        recipients: usize,
        level: Confidence,
    },
    /// `n` distinct output addresses.
    Batch { n: usize, level: Confidence },
}

impl Shape {
    pub fn level(&self) -> Confidence {
        match self {
            Shape::Consolidation { level, .. } | Shape::Batch { level, .. } => *level,
        }
    }

    /// Backward title's ‹shape› (§2 exact rules).
    pub fn describe(&self) -> String {
        match *self {
            Shape::Consolidation { n, recipients, .. } if recipients > 2 => {
                format!("{n} addresses spent together to {recipients} recipients")
            }
            Shape::Consolidation { n, .. } => format!("consolidation of {n} addresses"),
            Shape::Batch { n, .. } => format!("batch payout to {n} addresses"),
        }
    }
}

/// §3.3a "Exact rules for the shapes".
pub fn shape(tx: &UtxoTx, m: &Muts) -> Option<Shape> {
    let outs = spendable(tx);
    let out_addrs: HashSet<&Address> = outs.iter().filter_map(|o| o.address.as_ref()).collect();
    let recipients = out_addrs.len() + outs.iter().filter(|o| o.address.is_none()).count();
    let in_addrs: HashSet<&Address> = tx
        .inputs
        .iter()
        .filter_map(|i| i.address.as_ref())
        .collect();
    let n = in_addrs.len();
    if n >= 20 && (recipients <= 2 || recipients * 5 <= n) {
        return Some(Shape::Consolidation {
            n,
            recipients,
            level: if n >= 50 {
                Confidence::Medium
            } else {
                Confidence::Low
            },
        });
    }
    let n = out_addrs.len();
    let fewer = if m.batch_le {
        tx.inputs.len() <= n
    } else {
        tx.inputs.len() < n
    };
    if n >= 20 && fewer {
        return Some(Shape::Batch {
            n,
            level: if n >= 100 {
                Confidence::High
            } else if n >= 50 {
                Confidence::Medium
            } else {
                Confidence::Low
            },
        });
    }
    None
}

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    Mined,
    Tx0(Tx0),
    CoinJoin(Cj),
    Shape(Shape),
    Ordinary,
}

/// §3.3 "The kind of a transaction is decided once, in this order".
pub fn kind(tx: &UtxoTx, m: &Muts) -> Kind {
    if tx.is_coinbase() {
        return Kind::Mined;
    }
    if let Some(t) = tx0(tx, m) {
        return Kind::Tx0(t);
    }
    if let Some(c) = coinjoin(tx, m) {
        return Kind::CoinJoin(c);
    }
    if let Some(s) = shape(tx, m) {
        return Kind::Shape(s);
    }
    Kind::Ordinary
}

/// §3.3a busy address: both counts.
pub fn busy(s: &AddressSummary) -> Option<Confidence> {
    if s.tx_count >= 10_000 && s.spent_outputs >= 1_000 {
        Some(Confidence::High)
    } else if s.tx_count >= 1_000 && s.spent_outputs >= 100 {
        Some(Confidence::Medium)
    } else {
        None
    }
}

/// §3.3a: "the transactions that created its largest inputs (inputs by value, largest first,
/// equal values in input order; up to five distinct transactions)".
pub fn samples(tx: &UtxoTx) -> Vec<String> {
    let mut order: Vec<usize> = (0..tx.inputs.len()).collect();
    order.sort_by(|&a, &b| tx.inputs[b].value.cmp(&tx.inputs[a].value).then(a.cmp(&b)));
    let mut out: Vec<String> = Vec::new();
    for i in order {
        let Some(p) = &tx.inputs[i].prev_txid else {
            continue;
        };
        if !out.contains(p) {
            out.push(p.clone());
        }
        if out.len() == 5 {
            break;
        }
    }
    out
}

/// Post-mix precondition (§3.3a): "at least 5 inputs, at least 80% of them by count at a
/// standard denomination".
pub fn postmix_applies(tx: &UtxoTx) -> bool {
    let n = tx.inputs.len();
    let std = tx
        .inputs
        .iter()
        .filter(|i| standard_denomination(i.value))
        .count();
    n >= 5 && std * 10 >= n * 8
}

/// Regathering precondition (§3.3a): "exactly two outputs that are not OP_RETURN, and exactly
/// one of them a positive multiple of 1,000,000 sats".
pub fn regather_applies(tx: &UtxoTx) -> bool {
    let outs = spendable(tx);
    outs.len() == 2
        && outs
            .iter()
            .filter(|o| o.value > 0 && o.value % 1_000_000 == 0)
            .count()
            == 1
}

/// §3.3a deposit forwarding: the counts the rule decides on, from one history page.
#[derive(Debug, Clone, PartialEq)]
pub struct Deposit {
    pub receipts: usize,
    pub spends: usize,
    /// The addresses every spend on the page paid.
    pub paid: BTreeSet<Address>,
    /// The spends themselves, for what else they paid and spent.
    pub swept: Vec<UtxoTx>,
}

/// The spends of `a` among the transactions of two pages, "read as the first page is": confirmed,
/// each once, and, where there are 25 or more, without those of the oldest block.
pub fn spends_read(a: &Address, pages: &[UtxoTx]) -> Vec<UtxoTx> {
    let height = |t: &UtxoTx| t.block.as_ref().map(|b| b.height);
    let oldest = pages.iter().filter_map(height).min();
    let mut seen = HashSet::new();
    (pages.iter())
        .filter(|t| height(t).is_some() && (pages.len() < 25 || height(t) != oldest))
        .filter(|t| t.inputs.iter().any(|i| i.address.as_ref() == Some(a)))
        .filter(|t| seen.insert(t.txid.clone()))
        .cloned()
        .collect()
}

fn paid_by_it(t: &UtxoTx, a: &Address) -> bool {
    t.outputs
        .iter()
        .any(|o| o.value > 0 && o.address.as_ref() == Some(a))
}

/// §3.8 "The networks' counts": the block number of THORChain (0) or Maya (1) at a unix time, by the table.
fn network_block(k: usize, time: f64) -> Option<f64> {
    const NOON: f64 = 43_200.0;
    // days since 1970-01-01, number
    let (table, a_day): (&[(f64, f64)], f64) = if k == 0 {
        (
            &[
                (18_731.0, 67_401.0),
                (18_823.0, 1_475_802.0),
                (18_954.0, 3_018_254.0),
                (19_621.0, 12_694_848.0),
                (20_365.0, 23_116_966.0),
                (20_804.0, 29_129_192.0),
            ],
            13_700.0,
        )
    } else {
        (
            &[
                (19_462.0, 528_100.0),
                (19_637.0, 3_183_803.0),
                (20_148.0, 10_069_361.0),
                (20_772.0, 19_283_612.0),
            ],
            14_800.0,
        )
    };
    let day = (time - NOON) / 86_400.0;
    if day < table[0].0 {
        return None;
    }
    for w in table.windows(2) {
        if day < w[1].0 {
            let part = (day - w[0].0) / (w[1].0 - w[0].0);
            return Some(w[0].1 + part * (w[1].1 - w[0].1));
        }
    }
    let last = table[table.len() - 1];
    Some(last.1 + (day - last.0).floor() * a_day)
}

/// §3.8: `None` when the address is no swap network's vault; else the network's name, where one is told.
pub fn vault(
    a: &Address,
    page: &[UtxoTx],
    listed: impl Fn(&Address) -> Option<String>,
    m: &Muts,
) -> Option<Option<&'static str>> {
    const NETWORKS: [(&str, &str); 2] = [("THORChain", "thor1"), ("Maya Protocol", "maya1")];
    let mut seen = HashSet::new();
    let confirmed = page.iter().filter(|t| t.block.is_some());
    let mut txs: Vec<&UtxoTx> = confirmed.filter(|t| seen.insert(&t.txid)).collect();
    if page.len() >= 25 {
        let height = |t: &UtxoTx| t.block.as_ref().unwrap().height;
        let oldest = txs.iter().map(|t| height(t)).min();
        txs.retain(|t| Some(height(t)) != oldest);
    }
    let mut noted = 0;
    let mut told = [false; 2];
    let mut counted = [false; 2];
    let mut accounts = [0; 2];
    for t in txs {
        // "the text of its first OP_RETURN output that holds one"
        let texts = t
            .outputs
            .iter()
            .map(|o| ct_core::op_return_text(&o.script_pubkey));
        let Some(text) = texts.flatten().next() else {
            continue;
        };
        let mine = t
            .inputs
            .iter()
            .filter(|i| i.address.as_ref() == Some(a))
            .count();
        let (head, tail) = text.split_once(':').unwrap_or((&text, ""));
        let id = tail.chars().next().is_some_and(|c| c.is_ascii_hexdigit());
        if mine > 0 && matches!(head, "OUT" | "REFUND") && id {
            if mine == t.inputs.len() {
                noted += 1;
            } else if !m.vault_beside {
                return None;
            }
        } else if head == "MIGRATE" && text.contains(':') {
            let paid = t.outputs.iter().filter(|o| o.value > 0);
            let paid: Vec<&Address> = paid.filter_map(|o| o.address.as_ref()).collect();
            let others: Vec<&Address> = if mine > 0 {
                paid
            } else if paid.contains(&a) {
                t.inputs.iter().filter_map(|i| i.address.as_ref()).collect()
            } else {
                Vec::new()
            };
            for name in others.into_iter().filter(|x| *x != a).filter_map(&listed) {
                for (k, n) in NETWORKS.iter().enumerate() {
                    told[k] |= n.0 == name && !m.vault_migrate_none;
                }
            }
            if (mine > 0 || paid_by_it(t, a))
                && !tail.is_empty()
                && tail.chars().all(|c| c.is_ascii_digit())
            {
                for (k, count) in counted.iter_mut().enumerate() {
                    let own = network_block(k, t.block.as_ref().unwrap().time as f64);
                    let within = if m.vault_clock_wide { 1e6 } else { 150_000.0 };
                    *count |= own
                        .is_some_and(|o| (o - tail.parse::<f64>().unwrap()).abs() <= within)
                        && !m.vault_clock_none;
                }
            }
        } else if mine == 0 && text.len() >= 8 && text.contains(':') {
            let order =
                "= s swap + add a - wd withdraw $+ $- loan+ loan- donate d bond ~ trade+ trade- \
                         secure+ secure- r =< m=<"
                    .split(' ')
                    .any(|v| v == head.to_lowercase());
            let first = t.outputs.iter().find_map(|o| o.address.as_ref());
            if order && first == Some(a) {
                for (k, n) in NETWORKS.iter().enumerate() {
                    let low = text.to_lowercase();
                    let stands = low.match_indices(n.1).any(|(i, _)| {
                        m.vault_test_network
                            || matches!(low[..i].chars().last(), Some(':' | '/' | ','))
                    });
                    accounts[k] += usize::from(stands);
                }
            }
        }
    }
    if noted < if m.vault_nine { 9 } else { 10 } {
        return None;
    }
    let least = if m.vault_orders_two { 2 } else { 3 };
    let [thor, maya] = accounts;
    let ordered = |k: usize| {
        accounts[k] >= least
            && (m.vault_orders_mixed
                || if k == 0 {
                    maya == 0
                } else {
                    thor == 0 || (!m.vault_maya_alone && maya as f64 / (thor + maya) as f64 >= 0.05)
                })
    };
    if m.vault_disagree
        && let Some(k) = told.iter().position(|t| *t)
    {
        return Some(Some(NETWORKS[k].0));
    }
    let named: Vec<usize> = (0..2)
        .filter(|k| told[*k] || counted[*k] || ordered(*k))
        .collect();
    Some(match named[..] {
        [k] => Some(NETWORKS[k].0),
        _ => None,
    })
}

/// §3.3a "Deposit forwarding": `None` when the rule does not hold on `page`.
pub fn deposit(a: &Address, page: &[UtxoTx], m: &Muts) -> Option<Deposit> {
    // "leaving out unconfirmed transactions and repeats of a transaction, and, when the page
    // holds 25 or more transactions, those of its oldest block"
    let mut seen = HashSet::new();
    let mut txs: Vec<&UtxoTx> = page
        .iter()
        .filter(|t| t.block.is_some())
        .filter(|t| seen.insert(t.txid.clone()))
        .collect();
    if page.len() >= 25 && !m.deposit_full_keep {
        let oldest = txs
            .iter()
            .filter_map(|t| t.block.as_ref())
            .map(|b| b.height)
            .min();
        txs.retain(|t| t.block.as_ref().map(|b| b.height) != oldest);
    }
    let mine = |x: &Option<Address>| x.as_ref() == Some(a);
    let mut receipts: HashMap<&str, u64> = HashMap::new();
    let mut senders: HashSet<Vec<Option<String>>> = HashSet::new();
    let (mut spends, mut co_spent) = (0usize, 0usize);
    let mut paid: Option<BTreeSet<Address>> = None;
    let mut swept: Vec<UtxoTx> = Vec::new();
    let mut coins: Vec<(&str, u64)> = Vec::new();
    for t in &txs {
        let time = t.block.as_ref().unwrap().time;
        let from_a: Vec<_> = t.inputs.iter().filter(|i| mine(&i.address)).collect();
        let pays_a = t.outputs.iter().any(|o| mine(&o.address));
        if !from_a.is_empty() {
            // "no spend pays the address"
            if pays_a {
                return None;
            }
            // "no spend has more than 3 coins"
            if from_a.len() > 3 {
                return None;
            }
            spends += 1;
            swept.push((*t).clone());
            let to: BTreeSet<Address> =
                t.outputs.iter().filter_map(|o| o.address.clone()).collect();
            paid = Some(match paid {
                Some(p) => p.intersection(&to).cloned().collect(),
                None => to,
            });
            let others: HashSet<&Address> = t
                .inputs
                .iter()
                .filter_map(|i| i.address.as_ref())
                .filter(|x| *x != a)
                .collect();
            if others.len() >= 2 {
                co_spent += 1;
            }
            for i in from_a {
                if let Some(p) = &i.prev_txid {
                    coins.push((p.as_str(), time));
                }
            }
        } else if pays_a {
            receipts.insert(t.txid.as_str(), time);
            // "the set of its inputs' addresses (an input without an address counts as one
            // "none" entry)"
            let mut set: Vec<Option<String>> = t
                .inputs
                .iter()
                .map(|i| i.address.as_ref().map(|x| x.as_str().to_string()))
                .collect();
            set.sort();
            set.dedup();
            senders.insert(set);
        }
    }
    let delays: Vec<u64> = coins
        .iter()
        .filter_map(|(p, t)| receipts.get(p).map(|r| t.saturating_sub(*r)))
        .collect();
    let limit = 14 * 86_400;
    let soon = delays
        .iter()
        .filter(|&&d| {
            if m.deposit_days_lt {
                d < limit
            } else {
                d <= limit
            }
        })
        .count();
    let min_receipts = if m.deposit_receipts_four { 4 } else { 3 };
    let co = if m.deposit_co_gt {
        co_spent * 100 > 80 * spends
    } else {
        co_spent * 100 >= 80 * spends
    };
    let holds = receipts.len() >= min_receipts
        && senders.len() >= 3
        && spends >= 1
        && spends * 4 >= receipts.len() * 3
        && co
        && !delays.is_empty()
        && soon * 100 >= 80 * delays.len();
    holds.then_some(Deposit {
        receipts: receipts.len(),
        spends,
        paid: paid.unwrap_or_default(),
        swept,
    })
}

// ---- §3.4b a wallet that pays many people, batch after batch ----

/// The output a run would go on from: the largest that is no OP_RETURN, the first of equals.
fn run_change(tx: &UtxoTx) -> Option<&TxOutput> {
    let outs = spendable(tx);
    let most = outs.iter().map(|o| o.value).max()?;
    outs.into_iter().find(|o| o.value == most)
}

/// Whether the payment alone can be one of a run.
pub fn run_payment(tx: &UtxoTx, m: &Muts) -> bool {
    let paid: BTreeSet<&Address> = spendable(tx)
        .into_iter()
        .filter_map(|o| o.address.as_ref())
        .collect();
    let plain = match kind(tx, m) {
        Kind::Ordinary => true,
        Kind::Shape(s) => !matches!(s, Shape::Consolidation { .. }),
        _ => false,
    };
    tx.block.is_some()
        && plain
        && tx.inputs.len() <= if m.batches_four_in { 4 } else { 3 }
        && paid.len() >= if m.batches_four_out { 4 } else { 5 }
}

/// The output the next payment has to spend; `None` where the run ends here.
pub fn run_goes_on(tx: &UtxoTx, m: &Muts) -> Option<u32> {
    let o = run_change(tx)?;
    let known = tx
        .inputs
        .iter()
        .any(|i| i.script_type.as_ref() == Some(&o.script_type));
    (known || m.batches_type).then_some(o.index)
}

/// Whether `b`, which spent that output of `a`, is the same wallet's next payment.
pub fn run_next(a: &UtxoTx, b: &UtxoTx, m: &Muts) -> bool {
    let (Some(at), Some(bt)) = (&a.block, &b.block) else {
        return false;
    };
    let alike = a.version == b.version
        && (a.locktime == 0) == (b.locktime == 0)
        && a.inputs[0].sequence == b.inputs[0].sequence;
    run_payment(b, m)
        && (bt.time <= at.time + 86_400 || m.batches_late)
        && (alike || m.batches_habits)
}

/// The name alone: whether `b`, which spent the change of the run's last payment `a` and is no
/// payment of the run, is still the wallet's.
pub fn run_gathered(a: &UtxoTx, b: &UtxoTx, m: &Muts) -> bool {
    let (Some(at), Some(bt)) = (&a.block, &b.block) else {
        return false;
    };
    let most = run_change(a).map_or(0, |o| o.value) as f64;
    let alike = a.version == b.version
        && (a.locktime == 0) == (b.locktime == 0)
        && a.inputs[0].sequence == b.inputs[0].sequence;
    let outs = spendable(b);
    let several =
        built_by_several(b, m).is_some() || !matches!(kind(b, m), Kind::Ordinary | Kind::Shape(_));
    let same = |o: &TxOutput| outs.iter().filter(|x| x.value == o.value).count();
    !m.batches_end_none
        && (most / a.total_out() as f64 >= 0.9 || m.batches_end_small)
        && (bt.time <= at.time + 3 * 86_400 || m.batches_end_late)
        && (alike || m.batches_end_habits)
        && ((outs.len() >= 2 && outs.iter().all(|o| same(o) < 5)) || m.batches_end_outputs)
        && (!several || m.batches_end_several)
}

/// How many different addresses the payments pay beside the outputs they go on from.
pub fn run_receivers(run: &[UtxoTx], m: &Muts) -> usize {
    let mut all = BTreeSet::new();
    for tx in run {
        let on = run_change(tx).and_then(|o| o.address.as_ref());
        all.extend(
            spendable(tx)
                .into_iter()
                .filter_map(|o| o.address.as_ref())
                .filter(|a| m.batches_change || Some(*a) != on),
        );
    }
    all.len()
}

/// The guard: what one holder dividing their own money makes too.
pub fn run_one_holder(run: &[UtxoTx], m: &Muts) -> bool {
    let paid: Vec<&TxOutput> = run
        .iter()
        .flat_map(|tx| {
            let on = run_change(tx).map(|o| o.index);
            spendable(tx)
                .into_iter()
                .filter(move |o| Some(o.index) != on)
        })
        .collect();
    let equal = |f: &dyn Fn(&TxOutput, &TxOutput) -> bool| {
        paid.iter()
            .map(|a| paid.iter().filter(|b| f(a, b)).count())
            .max()
            .unwrap_or(0) as f64
            / paid.len().max(1) as f64
    };
    (equal(&|a, b| a.value == b.value) >= 0.5 && !m.batches_equal)
        || (equal(&|a, b| a.script_type == b.script_type) >= 0.98 && !m.batches_one_type)
}

/// §3.4c, "alike": put together like the wallet's first payment.
pub fn home_alike(f: &UtxoTx, n: &UtxoTx) -> bool {
    f.version == n.version
        && (f.locktime == 0) == (n.locktime == 0)
        && f.inputs[0].sequence == n.inputs[0].sequence
}

/// §3.4c: "coins of one address alone".
pub fn home_one_address(tx: &UtxoTx) -> bool {
    let all: BTreeSet<Option<&Address>> = tx.inputs.iter().map(|i| i.address.as_ref()).collect();
    all.len() == 1 && all.iter().all(|a| a.is_some())
}

/// §3.4c: "at least 2 different addresses".
pub fn home_pays_two(tx: &UtxoTx, m: &Muts) -> bool {
    home_paid(tx) >= 2 || m.home_one_out
}

/// §3.4c: how many different addresses it pays.
fn home_paid(tx: &UtxoTx) -> usize {
    let all: BTreeSet<&Address> = tx
        .outputs
        .iter()
        .filter_map(|o| o.address.as_ref())
        .collect();
    all.len()
}

/// §3.4c: "none of them one it spends from".
pub fn home_pays_itself(tx: &UtxoTx) -> bool {
    (tx.outputs.iter())
        .any(|o| o.address.is_some() && tx.inputs.iter().any(|i| i.address == o.address))
}

/// §3.4c: "a new type is P2WPKH, P2WSH or P2TR".
pub fn home_new_type(t: &ScriptType) -> bool {
    [ScriptType::P2wpkh, ScriptType::P2wsh, ScriptType::P2tr].contains(t)
}

/// §3.4c "Where the run begins".
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HomeStart {
    Pays,
    Moves,
    Gathers,
    Rounds,
    Rates,
}

/// §3.4c "F.", what the transaction alone shows; `at` is the type of the coin's address.
pub fn home_begins(f: &UtxoTx, at: &ScriptType, m: &Muts) -> Option<HomeStart> {
    let most = if m.home_four_in { 4 } else { 3 };
    let asked = (home_old_type(at) || (m.home_new_type && home_new_type(at)))
        && f.block.is_some()
        && (!home_pays_itself(f) || m.home_back)
        && built_by_several(f, m).is_none();
    let (few, one) = (f.inputs.len() <= most, home_one_address(f));
    if !asked {
        None
    } else if f.outputs.len() == 1 {
        let o = &f.outputs[0];
        (o.address.is_some() && home_new_type(&o.script_type) && !m.home_moves_none)
            .then_some(HomeStart::Moves)
    } else if home_paid(f) >= if m.home_four_paid { 4 } else { 5 } {
        (few || one).then_some(HomeStart::Pays)
    } else if home_rest(f, m).is_some() && !m.home_rounds_none {
        Some(HomeStart::Rounds)
    } else if home_rate(f, m) && !m.home_rate_none {
        Some(HomeStart::Rates)
    } else {
        (few && !one && !m.home_gathers_none).then_some(HomeStart::Gathers)
    }
}

/// §3.4c "A round payment": the output that is its uneven rest.
pub fn home_rest<'a>(t: &'a UtxoTx, m: &Muts) -> Option<&'a TxOutput> {
    if t.inputs.len() != 1 || t.outputs.len() != 2 || home_paid(t) != 2 || home_pays_itself(t) {
        return None;
    }
    let spent = &t.inputs[0];
    spent.address.as_ref()?;
    let whole = if m.home_rounds_half { 50_000 } else { 100_000 };
    for (c, other) in [(0, 1), (1, 0)] {
        let (c, other) = (&t.outputs[c], &t.outputs[other]);
        let uneven = c.value % 100 != 0 || (m.home_rounds_rest && c.value % 1_000 != 0);
        let kind = Some(&c.script_type) == spent.script_type.as_ref() || m.home_rounds_type;
        if uneven && kind && other.value != 0 && other.value % whole == 0 {
            return Some(c);
        }
    }
    None
}

/// §3.4c "The same fee rate": "spends one coin, pays two addresses, neither the coin's and one at least
/// of its type, and pays 2 satoshis per virtual byte or more".
pub fn home_rate(t: &UtxoTx, m: &Muts) -> bool {
    if t.inputs.len() != 1 || t.outputs.len() != 2 || home_paid(t) != 2 || home_pays_itself(t) {
        return false;
    }
    let spent = &t.inputs[0];
    let kind = t
        .outputs
        .iter()
        .any(|o| Some(&o.script_type) == spent.script_type.as_ref());
    let least = if m.home_rate_least { 1 } else { 2 };
    spent.address.is_some() && kind && t.vsize > 0 && t.fee >= least * u64::from(t.vsize)
}

/// "the two fee rates differ by no more than one percent" of the first.
pub fn home_same_rate(t: &UtxoTx, n: &UtxoTx, m: &Muts) -> bool {
    let first = i128::from(t.fee) * i128::from(n.vsize);
    let then = i128::from(n.fee) * i128::from(t.vsize);
    let part = if m.home_rate_wide { 20 } else { 100 };
    first > 0 && then > 0 && (first - then).abs() * part <= first
}

pub fn home_old_type(t: &ScriptType) -> bool {
    [ScriptType::P2pkh, ScriptType::P2sh].contains(t)
}

/// §3.4c: "spends coins of one address alone, pays at least 5 different addresses, none of them that one,
/// and shows no sign of several parties".
pub fn home_pays_several(t: &UtxoTx, least: usize, m: &Muts) -> bool {
    t.block.is_some()
        && home_one_address(t)
        && home_paid(t) >= least
        && !home_pays_itself(t)
        && built_by_several(t, m).is_none()
}
