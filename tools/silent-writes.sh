#!/usr/bin/env bash
# K-05 ratchet: a write, rename, copy, link or mode change whose error is dropped (`let _ = ...`) must say why on the same line
# (`// ignore-ok: reason`); everything else reports through config::write_state, put_bytes, chmod or an eprintln.
#   tools/silent-writes.sh            check against tools/silent-writes-baseline
#   tools/silent-writes.sh --list     every place
#   tools/silent-writes.sh --update   record the count (only after fixing some)
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT/shell" || exit 1
list() {
  grep -rnE 'let _ = .*(write_atomic|fs::write|fs::rename|fs::copy|set_permissions|symlink|remove_file|remove_dir_all|create_dir_all)' --include='*.rs' src px/src agents/src game/src updates/src 2>/dev/null |
    grep -vE 'ignore-ok|/i18n[a-z_]*\.rs:' | cut -c1-170
}
n="$(list | wc -l)"
BASE="$ROOT/tools/silent-writes-baseline"
want="$(cat "$BASE" 2>/dev/null || echo 0)"
# the shell crate itself (src/) must be clean; the other crates (px, agents, game, updates) are a ratchet that may only fall
shell_n="$(list | grep -c '^src/' || true)"
case "${1:-}" in
  --list) list; echo "total: $n (shell crate: $shell_n, baseline $want)"; exit 0 ;;
  --update) echo "$n" >"$BASE"; echo "baseline set to $n"; exit 0 ;;
esac
if ((shell_n > 0 || n > want)); then
  list
  printf '\e[31m✗ silent writes: %d place(s) (shell crate %d, baseline %d): report the error, or add // ignore-ok: reason\e[0m\n' "$n" "$shell_n" "$want"
  exit 1
fi
printf '\e[32m✓ silent writes: %d outside the shell crate (baseline %d), none inside it\e[0m\n' "$n" "$want"

