#!/usr/bin/env bash
# One timed check; prints its seconds, its result and how many requests each host answered.
set -u
log="$RUNNER_TEMP/requests.tsv"; rm -f "$log"
if [ "$1" = with ]; then
  export CT_ELECTRUM="electrum.blockstream.info:50002,electrum.emzy.de:50002,electrum.bitaroo.net:50002"
else
  unset CT_ELECTRUM
fi
start=$(date +%s)
CT_VERIFY_TRACE=1 CT_REQUEST_LOG="$log" timeout 3000 ./target/release/chaintrail btc verify "$RUNNER_TEMP/rec.json"
code=$?
echo "RESULT $1: $(( $(date +%s) - start )) seconds, exit $code"
cut -f2,3 "$log" | sort | uniq -c
sleep 60
