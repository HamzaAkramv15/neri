#!/usr/bin/env bash
# The music path on a PRIVATE audio server: a throwaway pipewire + pipewire-pulse with one null sink lives in its own runtime folder, the nested
# shell is pointed at it (PULSE_SERVER), a pretend MPRIS player says a track is playing and a real tone is played into the sink; the e2e case `music`
# checks that the island shows the track and that the equaliser (parec on the sink's monitor) measures real samples.
# What this proves: the shell's pactl / parec path, the player watcher and the island media pill against a real pulse protocol server.
# What it does not: the live pipewire, real hardware, a real player app (the player is a stub speaking MPRIS), the sound card.
# Nothing here touches the live audio server: no PULSE_SERVER of the live session is used and the runtime folder is a new one.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
for b in pipewire pipewire-pulse pactl paplay ffmpeg; do command -v "$b" >/dev/null || { echo "music-path: $b is missing, nothing to run"; exit 0; }; done
T="$(mktemp -d)"; A="$T/audio"; mkdir -p "$A" && chmod 700 "$A"
PIDS=()
cleanup() { for p in "${PIDS[@]:-}"; do [[ -n $p ]] && kill "$p" 2>/dev/null; done; rm -rf "$T"; }
trap cleanup EXIT
CLEAN=(env -i HOME="$T" XDG_RUNTIME_DIR="$A" PATH=/usr/bin:/bin LANG=C.UTF-8)
"${CLEAN[@]}" pipewire >"$T/pw.log" 2>&1 & PIDS+=($!)
sleep 1.5
"${CLEAN[@]}" pipewire-pulse >"$T/pp.log" 2>&1 & PIDS+=($!)
SOCK="$A/pulse/native"
for _ in $(seq 1 30); do [[ -S $SOCK ]] && break; sleep 0.3; done
[[ -S $SOCK ]] || { echo "music-path: the private pulse server did not start"; tail -5 "$T/pw.log" "$T/pp.log"; exit 1; }
PS=(env -i HOME="$T" XDG_RUNTIME_DIR="$A" PATH=/usr/bin:/bin LANG=C.UTF-8 PULSE_SERVER="unix:$SOCK")
"${PS[@]}" pactl load-module module-null-sink sink_name=neri_test sink_properties=device.description=neri_test >/dev/null || { echo "music-path: no null sink"; exit 1; }
"${PS[@]}" pactl set-default-sink neri_test
# a chord with energy in several bands, long enough for the whole check
ffmpeg -loglevel error -y -f lavfi -i "sine=frequency=220:duration=12" -f lavfi -i "sine=frequency=880:duration=12" -f lavfi -i "sine=frequency=3520:duration=12" -filter_complex "amix=inputs=3:normalize=0,volume=0.8" "$T/tone.wav" || { echo "music-path: no tone"; exit 1; }
export NESTED_PULSE="unix:$SOCK" E2E_MUSIC="unix:$SOCK" E2E_TONE="$T/tone.wav"
"$ROOT/tools/e2e.sh" music
