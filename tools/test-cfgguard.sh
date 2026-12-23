#!/usr/bin/env bash
# K-03/K-04, the end-to-end proof of the niri config safety net: with the real `niri validate` and a throwaway home, a config that was good and
# is then broken (a part file with garbage in it) is put back by `neri niri guard`; the broken copy is kept beside it; a valid config is left alone.
#   tools/test-cfgguard.sh            (skipped, exit 0, when niri is not installed)
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${NERI_SHELL_BIN:-$ROOT/shell/target/release/neri-shell}"
command -v niri >/dev/null 2>&1 || { echo "cfgguard: skipped, niri is not installed"; exit 0; }
[[ -x $BIN ]] || { echo "cfgguard: no built shell at $BIN"; exit 2; }
TMP="$(mktemp -d "${TMPDIR:-/tmp}/neri-cfgguard.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
fail=0
ok() { printf '\e[32m✓ %s\e[0m\n' "$1"; }
bad() { printf '\e[31m✗ %s\e[0m\n' "$1"; fail=1; }
H="$TMP/h"
mkdir -p "$H"
run() { env -i HOME="$H" PATH="/usr/bin:/bin:$(dirname "$BIN")" LANG=C.UTF-8 XDG_CONFIG_HOME="$H/.config" XDG_STATE_HOME="$H/.local/state" XDG_CACHE_HOME="$H/.cache" XDG_DATA_HOME="$H/.local/share" NERI_NO_KBD=1 NERI_FROZEN_NOW=1795000000 "$BIN" "$@"; }
# the include line in config.kdl names ~/.config/neri/niri: validate with the throwaway home, not the real one
valid() { env -i HOME="$H" PATH="/usr/bin:/bin" XDG_CONFIG_HOME="$H/.config" niri validate -c "$H/.config/niri/config.kdl" >/dev/null 2>&1; }

run niri write >/dev/null 2>&1; run niri connect >/dev/null 2>&1
valid && ok "a fresh neri config validates" || { bad "the fresh config does not validate"; exit 1; }
run niri guard >"$TMP/g1.log" 2>&1
[[ -d $H/.local/state/neri/niri-last-good && -f $H/.local/state/neri/niri-last-good/config.kdl ]] && ok "a good config is copied as the last good one" || bad "no last good copy was made"
grep -q "is fine" "$TMP/g1.log" && ok "a good config is left alone" || bad "the guard did not say the config is fine: $(cat "$TMP/g1.log")"

good="$(cat "$H/.config/neri/niri/binds.kdl")"
echo "garbage {{{" >>"$H/.config/neri/niri/binds.kdl"
valid && bad "the corrupted config still validates (the test is not testing anything)" || ok "a corrupted part makes niri refuse the config"
run niri guard >"$TMP/g2.log" 2>&1
valid && ok "the guard puts the last good config back" || bad "the config is still broken after the guard: $(cat "$TMP/g2.log")"
[[ "$(cat "$H/.config/neri/niri/binds.kdl")" == "$good" ]] && ok "the part file is exactly as it was" || bad "the part file differs from the good one"
ls -d "$H/.local/state/neri"/niri-broken-* >/dev/null 2>&1 && ok "the broken copy is kept" || bad "the broken copy was not kept"
grep -q "last good copy is back" "$TMP/g2.log" && ok "the guard says what it did" || bad "the guard was silent: $(cat "$TMP/g2.log")"
grep -q "niri config guard" "$H/.local/state/neri/journal.jsonl" 2>/dev/null && ok "the restore is in the journal" || bad "the restore is not in the journal"
exit $fail
