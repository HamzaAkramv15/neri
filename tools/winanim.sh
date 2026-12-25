#!/usr/bin/env bash
# Window open and close animation of niri, frame by frame, in a NESTED niri (nothing touches the live session): for each mode the shell's own
# `neri-shell config kdl` is written after base.kdl (what the include order does), a window is opened and closed, wf-recorder films the nested
# output and tools/winanim_frames.py checks the frames (first frame not blank or flashing, length, scale, no overshoot).
#   tools/winanim.sh [MODE...]   MODE: orbit dissolve fade off (default: all)   frames and the film: WINANIM_OUT=DIR
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SHELLBIN="$ROOT/shell/target/release/neri-shell"
HOST="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/${WAYLAND_DISPLAY:-}"
if [[ ! -S $HOST || ! -x $SHELLBIN ]] || ! command -v niri wf-recorder kitty ffmpeg >/dev/null; then echo "winanim: needs a Wayland session, niri, wf-recorder, kitty, ffmpeg and a release shell: nothing to run"; exit 0; fi
NIRI="$HOME/.local/lib/neri-niri/current/niri"; [[ -x $NIRI ]] || NIRI="$(command -v niri)"
OUT="${WINANIM_OUT:-$(mktemp -d)}"; mkdir -p "$OUT"
modes=("$@"); [[ ${#modes[@]} -gt 0 ]] || modes=(orbit dissolve fade off)
fail=0
one() {
  local m="$1"
  D="$(mktemp -d)"; mkdir -p "$D/home/.config/neri" "$D/run"; chmod 700 "$D/run"
  case "$m" in
    orbit) j='{"look":"orbit","windowAnim":"look"}' ;;
    dissolve) j='{"look":"hybrid","windowAnim":"look"}' ;;
    fade) j='{"windowAnim":"fade"}' ;;
    off) j='{"windowAnim":"off"}' ;;
    *) echo "winanim: unknown mode $m"; exit 2 ;;
  esac
  echo "$j" >"$D/home/.config/neri/shell.json"
  cp "$ROOT/config/niri/base.kdl" "$D/base.kdl"
  env -i HOME="$D/home" XDG_CONFIG_HOME="$D/home/.config" PATH=/usr/bin:/bin "$SHELLBIN" config kdl >"$D/rules.kdl"
  printf 'include "base.kdl"\ninclude "rules.kdl"\n' >"$D/cfg.kdl"
  "$NIRI" validate -c "$D/cfg.kdl" >/dev/null 2>&1 || { echo "✗ $m: niri rejects the generated config"; rm -rf "$D"; return 1; }
  setsid env XDG_RUNTIME_DIR="$D/run" WAYLAND_DISPLAY="$HOST" "$NIRI" -c "$D/cfg.kdl" >"$D/niri.log" 2>&1 &
  NP=$!
  sleep 3
  sock="$(cd "$D/run" && echo wayland-[0-9]* | cut -d' ' -f1)"
  mkdir -p "$OUT/$m"
  (
    export XDG_RUNTIME_DIR="$D/run" WAYLAND_DISPLAY="$sock"
    wf-recorder -c libx264rgb -p preset=ultrafast -p crf=0 -f "$OUT/$m/rec.mkv" -y >/dev/null 2>&1 &
    WP=$!
    sleep 1
    kitty -o background=#2a4a8a -o foreground=#ffffff -o remember_window_size=no -o confirm_os_window_close=0 --class wa-test sleep 3 >/dev/null 2>&1
    sleep 1
    kill -INT "$WP" 2>/dev/null; sleep 1.5; kill -KILL "$WP" 2>/dev/null; wait "$WP" 2>/dev/null  # an idle compositor sends no frame, so the recorder may not see the signal
  )
  kill -TERM -- "-$NP" 2>/dev/null || kill -TERM "$NP" 2>/dev/null
  sleep 0.5; rm -rf "$D"
  python3 -I "$ROOT/tools/winanim_frames.py" "$m" "$OUT/$m"
}
for m in "${modes[@]}"; do
  for _ in 1 2 3; do
    one "$m"; rc=$?
    [[ $rc -eq 3 ]] || break
    echo "  (the recorder dropped frames, filming again)"
  done
  [[ $rc -eq 0 ]] || fail=1
done
echo "pictures: $OUT"
exit $fail
