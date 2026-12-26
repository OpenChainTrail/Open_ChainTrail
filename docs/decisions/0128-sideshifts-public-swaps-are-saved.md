# 0128: SideShift's public list of swaps is read several times an hour and kept on a branch of its own

**Status:** Accepted (2026-12-24). The owner was asked whether to set up "a free hourly job that saves them", the
saved list being public on the project's GitHub page, and said yes the same day.

## Context
SideShift swaps one coin for another without an account. Money traced into it comes out on another chain at another
address, and the ledgers do not link the two. SideShift itself publishes both halves: its public interface lists the
latest 100 finished swaps, each with the time it was created, the coin, network and exact amount that went in, and
what was paid out for it. There is no address and no transaction in it, but an exact amount and a time are enough to
find the two payments on their chains. In the linking study of 2026-12-24 the list confirmed 13 of 13 payments
from the address the study took for SideShift's Tron wallet.

The list reaches back an hour or two (100 minutes when read at 15:08 UTC on 2026-12-24), and more than 100 is refused.
Nobody keeps what falls off the end. Every hour not read is lost for good.

## Decision
1. **A free scheduled job reads the list and keeps every row.** `.github/workflows/sideshift-swaps.yml` runs
   `tools/save_sideshift_swaps.py`: one request, without a key, and only the rows not held yet are added. A row is
   kept word for word, amounts as the text SideShift gave, never changed and never taken away.
2. **On a branch of its own, `data/sideshift-swaps`,** one file per day (UTC), which only that job writes. Not on
   `main`: that would be dozens of commits a day between the program's own. Not as files of a release: the app's
   version check reads the release list (ADR-0065). The branch keeps **one commit a day**, written again at each
   reading of the day, so that a year of about 1,500 swaps a day adds some 12 MB to a repository of 400 MB. The new
   commit is pushed only over the one that was read, so two runs can never lose each other's rows.
3. **Holes are written down.** The list is in the order in which swaps finished (checked on answers ten minutes
   apart: new swaps on top, then the old list as it was). So where a new answer holds a swap the branch already had,
   nothing between the two readings is missing. `periods.csv` lists the stretches in which every reading overlapped
   the one before; a reading without an overlap starts a new line. Whoever uses the list later can say "not in the
   list" only for a time inside a stretch.
4. **Many starts are asked for, because few come.** GitHub starts scheduled runs late or not at all when it is busy:
   of the Mac check's 39 hourly starts between 2026-12-23 00:23 and 2026-12-24 14:23 UTC, 6 came. So this job asks for one
   every ten minutes, and the end of a CI run starts it too. A start less than five minutes after the last reading
   asks nothing. SideShift gets at most one request in five minutes.
5. **A new form loses nothing.** An entry the tool does not know, or one with a field more, is kept as received in
   `unread.jsonl`, up to 5 MB, and the run that finds it fails, so that somebody teaches the tool the new form. An
   error page is not kept.
6. **Swaps saved elsewhere can fill a hole:** the workflow's `rows` input takes SideShift's own rows, for the time
   before the first run or an outage. They are added as rows; `periods.csv` still shows the hole, because nobody
   knows what they missed themselves.

## What it is and is not
What the branch holds is SideShift's statement, not a fact of a ledger, and not checked against one. It names nobody. It
is not shown in the app yet: using it to follow a payment through SideShift by its exact amount is the next step,
with a decision record of its own. A match by amount and time stays "possibly", however exact.

## Not chosen
- **Holding one machine all day,** asking and waiting in between: no hole, but a machine kept busy with sleeping.
- **A waiting time on a GitHub environment,** which would start each run exactly on time without a machine: needs a
  setting only the owner can make. It is the next step if the stretches in `periods.csv` turn out short. (Taken the next day, see the addendum.)
- **Only the coins ChainTrail reads** (about half of the rows): what is not saved today cannot be had later.

## Consequences
- The branch must not be deleted, and no person or agent commits to it. A clone of the whole repository brings it along;
  `git clone --single-branch` does not.
- GitHub stops scheduled runs after 60 days without a commit on the repository; `docs/IF_THE_OWNER_IS_AWAY.md` says
  where to switch them on again.
- If SideShift ends the list or refuses the job, the runs fail and what is saved stays.

## Addendum, 2026-12-25: each run starts the next one
The first day had one hole, 2 hours 28 minutes long (2026-12-24, 21:17 to 23:44 UTC): nobody pushed anything, so no CI run ended, and GitHub
left out every scheduled start. In the next 14 hours 45 minutes nothing was missed, but of its 47 readings nearly all came from CI runs: once
work on the program slows down, the holes come back.

So the waiting time on a GitHub environment, "not chosen" above, is used after all. A second job in the workflow waits in the environment
`sideshift-timer` and then starts the workflow again. No machine runs while it waits, and it costs nothing. The owner sets the environment up once:
name `sideshift-timer`, wait timer 30 minutes, for the branch `main` only.

- **Only behind a real waiting time.** Without one the runs would start one another without end. Each run asks GitHub for the environment and starts
  nothing where it is missing, has less than 10 minutes, or cannot be read. Until the owner has made it, the job works as before.
- **One run waits at a time.** A run that finds another one waiting adds none. If the chain breaks, the next start by the schedule or a CI run
  begins it again.
- **After a failed reading too,** because the next one may still close the hole. SideShift still gets at most one request in five minutes.
- The second job may start workflows (`actions: write`) and nothing else; `tools/locks.json` says so.

## Addendum, 2026-12-26: only CI runs of `main` start it as well
The chain ran from its first start for more than eight hours without a break and without a hole. Beside it, every CI run of a pull request still
started the workflow: 11 starts in 37 minutes on a busy evening. They did no harm (a second waiting run is never made, and SideShift was asked at most
once in five minutes), but they were of no more use. A CI run of `main` and the schedule stay, to begin the chain again should it break. The
request that starts the next run is made up to four times, because the chain hangs on it.
