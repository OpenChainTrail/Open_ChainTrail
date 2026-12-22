#!/usr/bin/env bash
# Temporary test (Linux, or Ubuntu inside WSL on Windows): one recorded Bitcoin trace is
# checked four times against the chain, without and with Electrum servers turn about.
# Nothing is installed and nothing is saved outside this folder. Each check stops by
# itself after 100 minutes. Results: results.txt.
cd "$(dirname "$0")" || exit 1
chmod +x ./chaintrail
servers="electrum.blockstream.info:50002,electrum.emzy.de:50002,electrum.bitaroo.net:50002"
echo "Bitcoin facts check, timed. Started $(date '+%Y-%m-%d %H:%M')" > results.txt
n=0
for mode in without with without with; do
  n=$((n + 1))
  if [ "$mode" = with ]; then export CT_ELECTRUM="$servers"; else unset CT_ELECTRUM; fi
  echo "Check $n of 4 ($mode Electrum) started $(date +%H:%M). This can take 20 to 90 minutes."
  start=$(date +%s)
  CT_VERIFY_TRACE=1 CT_REQUEST_LOG="requests-$n-$mode.tsv" timeout 6000 \
    ./chaintrail btc verify recording.json --no-cache > "check-$n-$mode.txt" 2> "progress-$n-$mode.txt"
  code=$?
  line="Check $n, $mode Electrum: $(( $(date +%s) - start )) seconds, exit $code"
  echo "$line"
  { echo "$line"; tail -n 12 "check-$n-$mode.txt" | sed 's/^/    /'; grep -E 'answers|left alone' "progress-$n-$mode.txt" | sed 's/^/    /'; } >> results.txt
  [ "$n" -lt 4 ] && sleep 120
done
echo "Ended $(date '+%Y-%m-%d %H:%M')" >> results.txt
echo "Finished. The results are in results.txt in this folder."
