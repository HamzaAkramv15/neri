#!/usr/bin/env bash
# By hand on any branch or worktree: renders every shot target and lists stair-stepped round edges (target, coordinates, 4x crop path).
# Fix a finding by drawing with cv.plate / cv.rounded / cv.round_ring (docs/SHAPES.md), then `tools/shapes-scan.sh --update` only if the total fell.
exec python3 "$(dirname "${BASH_SOURCE[0]}")/shapescan.py" "$@"
