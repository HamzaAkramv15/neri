#!/usr/bin/env bash
# K-01: an update must never plan to remove an app that is installed, whatever the install record says.
# A throwaway HOME with the four apps installed and a record that lists none of them (what the
# live machine had on 2026-12-15): `install.sh --update --dry-run` must keep them; an explicit
# --no-<app> still removes (a person's choice), and the first-run setup's list stays the authority.
#   tools/test-keep-apps.sh
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/neri-keepapps.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
fail=0
ok() { printf '\e[32m✓ %s\e[0m\n' "$1"; }
bad() { printf '\e[31m✗ %s\e[0m\n' "$1"; fail=1; }

H="$TMP/home"
mkdir -p "$H/.local/bin" "$H/.local/state/neri" "$H/.local/share/applications"
for a in neri-shell neri-files neri-view neri-calc neri-play neri-shot; do
  printf '#!/bin/sh\nexit 0\n' >"$H/.local/bin/$a"
  chmod +x "$H/.local/bin/$a"
done
for a in neri-files neri-view neri-calc neri-play neri-shot; do : >"$H/.local/share/applications/$a.desktop"; done
# what the installer offered last time (it writes this on every run): a component in it and not in the
# record reads as «chosen off»; this is what the live machine had
echo "core files view calc play shot login games fork look" >"$H/.local/state/neri/components-known"

plan() { # the record's components, then the installer arguments
  local comps="$1"; shift
  printf '{"version":"3.4.3","commit":"x","dirty":false,"repo":"https://github.com/HamzaAkramv15/neri.git","components":"%s","date":1}\n' "$comps" >"$H/.local/state/neri/install.json"
  HOME="$H" NIRI_SOCKET='' XDG_CONFIG_HOME='' XDG_CACHE_HOME='' XDG_STATE_HOME='' XDG_DATA_HOME='' \
    timeout 60 "$ROOT/install.sh" --yes --dry-run --no-anim --lang en "$@" 2>&1
}

# 1. the record lists no apps: nothing is removed, and the apps are kept (rebuilt)
out="$(plan "core login games look" --update)"
if grep -q 'remove neri-' <<<"$out"; then bad "update plans to remove an installed app"; grep 'remove neri-' <<<"$out"; else ok "update over a record without apps removes nothing"; fi
for a in files view calc play shot; do
  grep -q "neri-$a" <<<"$out" && ok "  neri-$a is in the plan" || bad "  neri-$a is missing from the plan"
done

# 2. a repair (plain run over an installed Neri) removes nothing either
out="$(plan "core login games look")"
grep -q 'remove neri-' <<<"$out" && bad "repair plans to remove an installed app" || ok "repair removes nothing"

# 3. a person's explicit choice is still obeyed
out="$(plan "core login games look" --update --no-files)"
grep -q 'remove neri-files' <<<"$out" && ok "--no-files still removes neri-files" || bad "--no-files was ignored"
grep -q 'remove neri-view' <<<"$out" && bad "--no-files removed neri-view too" || ok "  and only it"

# 4. the first-run setup's list is the authority (it sends the whole choice)
out="$(plan "core login games look" --apply "shot agents")"
grep -q 'remove neri-files' <<<"$out" && ok "--apply without files removes neri-files" || bad "--apply list ignored"

# 5. an app that is not installed is not invented
rm -f "$H/.local/bin/neri-play" "$H/.local/share/applications/neri-play.desktop"
out="$(plan "core login games look" --update)"
grep -q 'neri-play' <<<"$out" && bad "an app that is not installed was added" || ok "a missing app stays missing"

((fail)) && { echo "test-keep-apps: FAILED"; exit 1; }
echo "test-keep-apps: all good"
