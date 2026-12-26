#!/usr/bin/env bash
# One command before every commit: build without warnings, i18n (static + every panel rendered
# in English), the English and Russian docs in step, shell syntax, niri config,
# installer dry run in a throwaway HOME.
# Touches nothing outside the repo and the temp dir. Usage: tools/check.sh [--fast]
#   --fast  skip the installer dry run
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(mktemp -d)"
# проверки не пишут в настоящую папку вида экрана входа (/var/lib/neri-greet/look)
mkdir -p "$TMP/greet-look"
export NERI_GREET_LOOK="$TMP/greet-look"
trap 'rm -rf "$TMP"' EXIT
# the bundled fonts, straight from the checkout: every machine (CI included) measures text with the same Noto Sans
export NERI_FONTS="$ROOT/fonts"
FAST=0
[[ ${1:-} == --fast ]] && FAST=1
fail=0
step() { printf '\e[1m── %s\e[0m\n' "$1"; }
bad() { printf '\e[31m✗ %s\e[0m\n' "$1"; fail=1; }
ok() { printf '\e[32m✓ %s\e[0m\n' "$1"; }

step "build (release, warnings are errors)"
out="$(cargo build --release --locked --workspace --message-format short --manifest-path "$ROOT/shell/Cargo.toml" 2>&1)"
if [[ $? -ne 0 ]]; then
  printf '%s\n' "$out" | grep -E '^(error|.*: error)' | head -20
  bad "build failed"
elif grep -q 'warning:' <<<"$out"; then
  grep 'warning:' <<<"$out" | grep -v 'generated [0-9]* warning' | head -20
  bad "build has warnings"
else
  ok "build"
fi
BIN="$ROOT/shell/target/release/neri-shell"

step "versions"
want="$(cat "$ROOT/VERSION")"
vbad=0
for f in "$ROOT"/shell/Cargo.toml "$ROOT"/shell/*/Cargo.toml; do
  [[ -f $f ]] || continue
  # neri-px has its own version: the modules take it by the tag px-vX.Y.Z (see shell/px/Cargo.toml)
  [[ $f == */shell/px/Cargo.toml ]] && continue
  v="$(sed -n '0,/^version = "\(.*\)"/s//\1/p' "$f")"
  [[ $v == "$want" ]] || { echo "${f#"$ROOT"/}: $v, VERSION: $want"; vbad=1; }
done
((vbad)) && bad "crate versions differ from VERSION (tools/release.sh sets them)" || ok "every crate is $want"

step "i18n"
DEV="$ROOT/shell/target/release/neri-dev"
"$DEV" check-i18n || bad "static i18n"
# README, CHANGELOG, docs/* and their .ru.md twins: one skeleton, links, anchors
"$DEV" check-docs && ok "docs: English and Russian in step" || bad "docs EN/RU (neri-dev check-docs)"
if [[ -x $BIN ]]; then
  # every panel drawn offscreen in English: any Russian text left on screen fails
  "$BIN" shot --defaults --lang en -o "$TMP/en" | grep untranslated
  [[ ${PIPESTATUS[0]} -eq 0 ]] && ok "shot --lang en: no Russian left" || bad "shot --lang en"
  "$BIN" shot --defaults --lang ru -o "$TMP/ru" >/dev/null || bad "shot --lang ru (render crashed?)"
fi
# the shell in Brazilian Portuguese: nothing left in Russian or English from the catalogs
"$BIN" shot --lang pt-BR -o "$TMP/pt" --defaults | grep untranslated
[[ ${PIPESTATUS[0]} -eq 0 ]] && ok "neri-shell shot --lang pt-BR" || bad "neri-shell shot --lang pt-BR"
# every language (a missing line shows in English): every text fits its place, nothing cut
fit=0
for lang in ru en pt-BR es de fr uk pl ar; do
  "$BIN" shot --defaults --fit --lang "$lang" -o "$TMP/$lang" >"$TMP/fit.log" 2>&1 || { grep -E "layout:|untranslated" "$TMP/fit.log" | head -10; fit=1; }
done
((fit)) && bad "neri-shell shot --fit (shorten the translation or give the text room)" || ok "neri-shell shot --fit: all eight languages, every text fits"
# the services' windows (neri-agents): both looks, three languages, nothing left untranslated
AG="$ROOT/shell/target/release/neri-agents"
printf '{"preset":"plain"}\n' >"$TMP/plain.json"
printf '{"preset":"neri","palette":"ash"}\n' >"$TMP/neri.json"
ag=0
for look in plain neri; do
  for lang in en ru pt-BR es de fr uk pl ar; do
    NERI_STYLE="$TMP/$look.json" "$AG" shot --lang "$lang" -o "$TMP/ag-$look-$lang" >"$TMP/ag.log" 2>&1 || { tail -5 "$TMP/ag.log"; ag=1; }
  done
done
((ag)) && bad "neri-agents shot" || ok "neri-agents shot: plain and neri, every language"
# widgets: every kind, framed, at every size, must fit inside its card (tools/widget-audit.sh)
if "$ROOT/tools/widget-audit.sh" >"$TMP/widgets.log" 2>&1; then ok "$(head -1 "$TMP/widgets.log")"; else cat "$TMP/widgets.log" | head -12; bad "widget cards (tools/widget-audit.sh)"; fi
# visual regression: the picture of every target that does not show the clock against tools/golden.txt
# K-12: the text of every surface is read against what lies behind it, over bright, dark, busy and two-tone wallpapers (a ratchet: it may only get better)
python3 "$ROOT/tools/readability.py" >"$TMP/readability.log" 2>&1; rc=$?
if ((rc == 0)); then ok "$(head -1 "$TMP/readability.log")"; elif ((rc == 3)); then echo "$(head -1 "$TMP/readability.log")"; else cat "$TMP/readability.log" | head -14; bad "readability (tools/readability.py; after improving a surface: tools/readability.py --update)"; fi
# the same with every panel at 30 % opacity: what the guard keeps readable when the owner makes the glass see-through (RG-5; also a ratchet)
python3 "$ROOT/tools/readability.py" --low >"$TMP/readability-low.log" 2>&1; rc=$?
if ((rc == 0)); then ok "$(head -1 "$TMP/readability-low.log") (30 % opacity)"; elif ((rc == 3)); then echo "$(head -1 "$TMP/readability-low.log")"; else cat "$TMP/readability-low.log" | head -14; bad "readability at 30 % (tools/readability.py --low; after improving a surface: --low --update)"; fi
if "$ROOT/tools/golden.sh" >"$TMP/golden.log" 2>&1; then ok "$(head -1 "$TMP/golden.log")"; else cat "$TMP/golden.log" | head -14; bad "visual regression (tools/golden.sh; after looking: tools/golden.sh --update)"; fi
step "lint and budget"
tools/lint.sh && ok "clippy ratchet and cargo-deny" || bad "lint (tools/lint.sh)"
tools/silent-writes.sh && ok "silent writes ratchet (file errors that are dropped)" || bad "silent writes (tools/silent-writes.sh --list)"
tools/shapes.sh && ok "shapes ratchet (hand-made round shapes)" || bad "shapes (tools/shapes.sh)"
tools/shapes-scan.sh --bin "$BIN" >"$TMP/shapescan.log" 2>&1 && ok "shape scan (stair-stepped round edges in every picture)" || { tail -5 "$TMP/shapescan.log"; bad "shape scan (tools/shapes-scan.sh lists target, coordinates and a 4x crop)"; }
tools/exposure.sh && ok "exposure ratchet (colours written into the code)" || bad "exposure (tools/exposure.sh)"
tools/detail-audit.sh && ok "detail audit ratchet (bare empty states, hand-made matching)" || bad "detail audit (tools/detail-audit.sh)"
# the idle measurement is taken in a nested session right after builds and pictures; on a busy machine a single reading can be off
# (seen 2026-12-09: 20 MB and 100 % cpu once, then three clean runs of the same build). One retry after a pause; a real regression fails both.
if tools/budget.sh 8; then ok "size and idle budget"; else
  echo "budget: measuring once more after a pause (a busy machine can distort one reading)"
  sleep 45
  tools/budget.sh 8 && ok "size and idle budget (second reading)" || bad "budget (tools/budget.sh)"
fi

step "unit tests"
"$ROOT/tools/test.sh" >"$TMP/test.log" 2>&1 && ok "cargo test" || { tail -20 "$TMP/test.log"; bad "cargo test"; }
# a package manager's build (Nix, distro packages): the updater is off (docs/PACKAGING.md)
"$ROOT/tools/test.sh" --release --locked -p neri-shell --features package-managed --quiet package_manager_owns_updates >"$TMP/managed.log" 2>&1 && ok "cargo test (package-managed)" || { tail -20 "$TMP/managed.log"; bad "cargo test --features package-managed"; }

step "scripts"
for f in "$ROOT"/install.sh "$ROOT"/installer/*.sh "$ROOT"/installer/lang/*.sh "$ROOT"/tools/*.sh "$ROOT"/packaging/*.sh; do
  bash -n "$f" || bad "syntax: ${f#"$ROOT"/}"
done
if command -v shellcheck >/dev/null; then
  shellcheck -S error -x "$ROOT"/install.sh "$ROOT"/installer/*.sh "$ROOT"/installer/lang/*.sh "$ROOT"/tools/*.sh "$ROOT"/packaging/*.sh || bad "shellcheck"
  # K-21: the warnings (reviewed 2026-12-16: none changes behaviour: unused language tables, a printed "~", optional word splitting) may not grow
  sc_now="$(shellcheck -x -f gcc -S warning "$ROOT"/install.sh "$ROOT"/installer/*.sh "$ROOT"/installer/lang/*.sh "$ROOT"/tools/*.sh "$ROOT"/packaging/*.sh 2>&1 | grep -c 'warning:\|error:')"
  sc_base="$(cat "$ROOT/tools/shellcheck-baseline" 2>/dev/null || echo 0)"
  if ((sc_now > sc_base)); then bad "shellcheck warnings: $sc_now, the baseline allows $sc_base (fix the new ones; never raise tools/shellcheck-baseline)"; else ok "shellcheck: $sc_now warnings, baseline $sc_base"; fi
fi
ok "scripts parsed"
# K-01: an update never plans to remove an installed app, whatever the record says
"$ROOT/tools/test-cfgguard.sh" >"$TMP/cfgguard.log" 2>&1 && ok "config guard: a broken niri config is put back (real niri validate)" || { tail -20 "$TMP/cfgguard.log"; bad "tools/test-cfgguard.sh"; }
"$ROOT/tools/test-keep-apps.sh" >"$TMP/keep-apps.log" 2>&1 && ok "update keeps installed apps" || { tail -20 "$TMP/keep-apps.log"; bad "tools/test-keep-apps.sh"; }
"$ROOT/tools/test-session-fallback.sh" >"$TMP/session-fallback.log" 2>&1 && ok "session safety net: previous build first, then packaged niri, config untouched" || { tail -20 "$TMP/session-fallback.log"; bad "tools/test-session-fallback.sh"; }
# the update helper's decisions (neri-fedora-update --when-safe): pure logic, no dnf, no root
python3 -B "$ROOT/tools/test_fedora_update.py" >"$TMP/fedora-update.log" 2>&1 && ok "update helper: when is it safe" || { tail -20 "$TMP/fedora-update.log"; bad "tools/test_fedora_update.py"; }
python3 -B "$ROOT/tools/icon-theme/test_gen.py" >"$TMP/icon-theme.log" 2>&1 && ok "icon theme: files, names, ink contrast" || { tail -20 "$TMP/icon-theme.log"; bad "tools/icon-theme/test_gen.py"; }

# checks of a local checkout that are not part of the repository
if [[ -x $ROOT/tools/check.local.sh ]]; then
  step "local"
  "$ROOT/tools/check.local.sh" || bad "tools/check.local.sh"
fi

step "niri config"
if command -v niri >/dev/null; then
  # what a new home gets: the starting config.kdl with neri's part (base, binds, rules) through one
  # include, and a config of one's own with the include line added at its top
  h="$TMP/niri-home"
  box=(env -u DBUS_SESSION_BUS_ADDRESS -u NIRI_CONFIG HOME="$h" XDG_CONFIG_HOME= XDG_STATE_HOME= XDG_CACHE_HOME= XDG_DATA_HOME= XDG_RUNTIME_DIR="$h" NIRI_SOCKET= WAYLAND_DISPLAY=)
  mkdir -p "$h"
  if "${box[@]}" "$BIN" niri connect >/dev/null && "${box[@]}" "$BIN" niri write && "${box[@]}" niri validate -c "$h/.config/niri/config.kdl" >/dev/null 2>&1; then
    ok "the starting config with neri's part validates"
  else
    bad "niri validate: the starting config"
  fi
  printf '// mine\ninput {\n}\nbinds {\n    Mod+Space { spawn "true"; }\n}\n' >"$h/.config/niri/config.kdl"
  if "${box[@]}" "$BIN" niri connect >/dev/null && grep -q "neri/niri/neri.kdl" "$h/.config/niri/config.kdl" && "${box[@]}" niri validate -c "$h/.config/niri/config.kdl" >/dev/null 2>&1; then
    ok "a config of one's own with neri's line validates"
  else
    bad "niri validate: a config of one's own with neri's line"
  fi
else
  echo "niri not installed, skipped"
fi

step "installer privilege flow (dry run only)"
if "$ROOT/tools/test-installer-privilege.sh" >"$TMP/priv.log" 2>&1; then
  ok "installer privilege flow"
else
  cat "$TMP/priv.log"
  bad "installer privilege flow (tools/test-installer-privilege.sh)"
fi

if ((!FAST)); then
  step "installer dry run (throwaway HOME)"
  mkdir -p "$TMP/home"
  # a first install, the same with root (the plan only: --dry-run never asks for it), an update
  for args in "--no-sudo" "" "--update" "--full" "--apply files\ shot\ agents" "--lang pt-BR --no-sudo" "--lang de --full"; do
    eval "argv=($args)"
    if HOME="$TMP/home" NIRI_SOCKET='' XDG_CONFIG_HOME='' XDG_CACHE_HOME='' XDG_STATE_HOME='' XDG_DATA_HOME='' \
      timeout 60 "$ROOT/install.sh" --yes --dry-run --no-anim --lang en "${argv[@]}" >"$TMP/dry.log" 2>&1; then
      ok "install.sh --dry-run $args"
    else
      tail -20 "$TMP/dry.log"
      bad "install.sh --dry-run $args"
    fi
  done
fi

echo
if ((fail)); then
  printf '\e[31mcheck: FAILED\e[0m\n'
  exit 1
fi
printf '\e[32mcheck: all good\e[0m\n'
