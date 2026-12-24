# SideShift's public list of swaps, saved

SideShift, a service that swaps one coin for another, publishes its latest 100 finished swaps at
<https://sideshift.ai/api/v2/recent-shifts>: when each was created, which coin and exactly how much went in, and
what came out. It names no address and no transaction. The list reaches back an hour or two only. A free
scheduled job of ChainTrail reads it several times an hour and keeps the rows here
([why and how](https://github.com/OpenChainTrail/Open_ChainTrail/blob/main/docs/decisions/0128-sideshifts-public-swaps-are-saved.md)).

- `2026/2026-12-24.csv`: the swaps created on that day (UTC), word for word as SideShift states them.
- `periods.csv`: the stretches in which every reading overlapped the one before, so that no swap that finished
  inside one is missing. Between two of them some are.
- `unread.jsonl`: only there when SideShift gave an entry in a form the job does not know.

What stands here is what SideShift said. It is not checked against any blockchain, and SideShift has no part
in this copy. Only the job writes this branch, and it keeps one commit a day.
