#!/usr/bin/env bash
# The neri-niri session safety net (neri-niri module, session.sh), with fake compositors in a throwaway home:
#  - a good current build runs and nothing else starts
#  - a broken current build falls back to the previous build FIRST, then to the packaged niri
#  - the journal line says what happened
#  - the packaged niri gets a temporary config copy without the fork's options; the real files are never touched
#   tools/test-session-fallback.sh      (skipped, exit 0, when the module's session.sh is not around)
set -uo pipefail
S="${NERI_SESSION_SH:-}"
if [[ -z $S ]]; then
  for c in "$HOME/neri-niri-fallback/session.sh" "$HOME/neri-modules/neri-niri/session.sh"; do [[ -f $c ]] && { S=$c; break; }; done
fi
[[ -f $S ]] || { echo "session-fallback: skipped, no neri-niri session.sh"; exit 0; }
TMP="$(mktemp -d "${TMPDIR:-/tmp}/neri-session.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
fail=0
ok() { printf '\e[32m✓ %s\e[0m\n' "$1"; }
bad() { printf '\e[31m✗ %s\e[0m\n' "$1"; fail=1; }

H="$TMP/h" L="$H/lib" R="$TMP/run"
mkdir -p "$H/.config/niri" "$H/.config/neri/niri" "$R"
cat >"$H/.config/niri/config.kdl" <<'K'
include optional=true "~/.config/neri/niri/neri.kdl"
K
printf 'include optional=true "rules.kdl"\n' >"$H/.config/neri/niri/neri.kdl"
printf 'window-rule {\n    allow-tearing true\n}\nlayer-rule {\n    hide-from "screen-capture"\n    show-only-in "screencast"\n}\n' >"$H/.config/neri/niri/rules.kdl"
cp "$H/.config/neri/niri/rules.kdl" "$TMP/rules.orig"; cp "$H/.config/niri/config.kdl" "$TMP/config.orig"

# a fake niri: mode good (runs the session, exits 0), crash (validates, dies on --session), norun (exit 1 at once)
mk() { # path mode name
  mkdir -p "$(dirname "$1")"
  cat >"$1" <<F
#!/bin/sh
case "\$1" in --version) [ "$2" = norun ] && exit 1; echo "niri $3"; exit 0;; validate) [ "$2" = norun ] && exit 1; exit 0;; esac
echo "$3 \$*" >>"$TMP/started"
prev=; for a in "\$@"; do [ "\$prev" = -c ] && cat "\$(dirname "\$a")/../neri/rules.kdl" >"$TMP/seen-rules"; prev=\$a; done
[ "$2" = good ] && exit 0
exit 1
F
  chmod +x "$1"
}
run() { : >"$TMP/started"; rm -f "$TMP/seen-rules" "$TMP/state/neri/niri-fallback.log"
  env -i HOME="$H" PATH="/usr/bin:/bin" XDG_RUNTIME_DIR="$R" XDG_STATE_HOME="$TMP/state" NERI_NIRI_LIB="$L" NERI_PACKAGED_NIRI="$TMP/pkg/niri" "$@" sh "$S" 2>"$TMP/err"; echo $? >"$TMP/rc"; }
log() { cat "$TMP/state/neri/niri-fallback.log" 2>/dev/null; }

mk "$TMP/pkg/niri" good packaged
mk "$L/aaa/niri" good previous; mk "$L/bbb/niri" good new
ln -sfn "$L/bbb" "$L/current"; ln -sfn "$L/aaa" "$L/previous"

run; [[ "$(cat "$TMP/started")" == "new --session" ]] && ok "a good current build runs alone" || bad "good build: started: $(cat "$TMP/started")"

mk "$L/bbb/niri" crash new
run
[[ "$(cat "$TMP/started")" == $'new --session\nprevious --session' ]] && ok "a crashing new build falls back to the previous build first" || bad "crash: started: $(cat "$TMP/started")"
grep -q "the new compositor exited with 1 right after the start; using the previous build (aaa)" "$TMP/err" && ok "the journal line says what happened" || bad "journal line: $(cat "$TMP/err")"
grep -q "right after the start" < <(log) && ok "the same line is in the log file" || bad "no log file line"

mk "$L/bbb/niri" norun new
run
grep -q "cannot start: it does not run; using the previous build" "$TMP/err" && [[ "$(cat "$TMP/started")" == "previous --session" ]] && ok "a binary that does not run is skipped, the previous build starts" || bad "norun: $(cat "$TMP/err") / $(cat "$TMP/started")"

mk "$L/aaa/niri" crash previous; mk "$L/bbb/niri" crash new
run
[[ "$(cat "$TMP/started")" == *"packaged -c "* ]] && ok "when both builds fail the packaged niri starts" || bad "both fail: started: $(cat "$TMP/started")"
grep -q "the previous compositor exited with 1 right after the start; using the packaged niri" "$TMP/err" && ok "the journal names the previous build's failure too" || bad "journal: $(cat "$TMP/err")"
if [[ -f $TMP/seen-rules ]] && ! grep -qE "allow-tearing|show-only-in|hide-from" "$TMP/seen-rules" && grep -q block-out-from "$TMP/seen-rules"; then ok "the packaged niri reads a copy without the fork's options"; else bad "temp config not as expected: $(cat "$TMP/seen-rules" 2>/dev/null)"; fi
cmp -s "$H/.config/neri/niri/rules.kdl" "$TMP/rules.orig" && cmp -s "$H/.config/niri/config.kdl" "$TMP/config.orig" && ok "your config files are byte for byte unchanged" || bad "a config file was rewritten"

rm -rf "$L/aaa" "$L/previous"; mk "$L/bbb/niri" crash new
run
[[ "$(cat "$TMP/started")" == *"packaged -c "* ]] && grep -q "using the packaged niri" "$TMP/err" && ok "with no previous build the packaged niri starts" || bad "no previous: $(cat "$TMP/err") / $(cat "$TMP/started")"

mk "$L/aaa/niri" good previous; touch -d '1 hour ago' "$L/aaa"; rm -f "$L/previous"
run
grep -q "previous --session" "$TMP/started" && ok "without the previous link the newest other build dir is used" || bad "no link: $(cat "$TMP/started")"
exit $fail
