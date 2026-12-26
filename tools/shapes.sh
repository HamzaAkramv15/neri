#!/usr/bin/env bash
# Ratchet: round shapes are drawn by ONE routine (neri_px::shape, reached through Canvas::plate / rounded / round_ring / highlight /
# shape::soft_shadow / shape::mask_runs, or widgetpanel::round_fill / round_ring / round_plate). A new hand-made shape (a private distance
# function, row-by-row span fills, a second ring or shadow routine) is counted here; the count may only go down.
# Usage: tools/shapes.sh [--update]
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BASE="$ROOT/tools/shapes-baseline"
# allowed homes: the shape module, the canvas, the deliberately pixel panel style, the vector icon rasteriser
pat='hard_fill\(|hard_ring\(|hard_shadow\(|hard_span\(|round_corners\(|cv\.shape\(|fn (sdf|circle|capsule|rrect|disc|cover)\('
n=$(cd "$ROOT/shell" && grep -rEn "$pat" src px/src --include=*.rs | grep -v 'shape-ok:' | grep -vE '^(px/src/shape\.rs|px/src/vicon\.rs|src/widgetpanel\.rs|px/src/gfx\.rs)' | wc -l)
if [[ ${1:-} == --update ]]; then echo "$n" >"$BASE"; echo "shapes: baseline $n"; exit 0; fi
want=$(cat "$BASE" 2>/dev/null || echo 0)
if ((n > want)); then
  echo "shapes: $n hand-made shape routines outside shape.rs (baseline $want). Draw round things with cv.plate / cv.rounded / cv.round_ring / cv.highlight, widgetpanel::round_plate, shape::soft_shadow (docs/SHAPES.md)"
  (cd "$ROOT/shell" && grep -rEn "$pat" src px/src --include=*.rs | grep -v 'shape-ok:' | grep -vE '^(px/src/shape\.rs|px/src/vicon\.rs|src/widgetpanel\.rs|px/src/gfx\.rs)')
  exit 1
fi
echo "shapes: $n hand-made shape routines (baseline $want)"
