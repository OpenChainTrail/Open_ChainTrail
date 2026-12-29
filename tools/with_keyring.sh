#!/usr/bin/env bash
# Runs a command with an unlocked, empty desktop keyring (gnome-keyring) of its own, for the test of
# the keychain on a machine without a desktop (ADR-0172). Call it inside a session bus:
#   dbus-run-session -- bash tools/with_keyring.sh COMMAND...
set -euo pipefail
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
# The daemon gets a folder of its own, so no keyring of the person's is opened or changed.
export XDG_RUNTIME_DIR="$home/run"
mkdir -m 700 "$XDG_RUNTIME_DIR"
printf 'test' | XDG_DATA_HOME="$home" gnome-keyring-daemon --unlock --components=secrets >/dev/null
"$@"
