#!/bin/bash
# usage: shots.sh OUTDIR [scale] target...
O=$1; S=$2; shift 2; mkdir -p $O
cd ~/yami-widgets
NERI_FONTS=$PWD/fonts NERI_FROZEN_NOW=1795000000 shell/target/release/neri-shell shot --defaults --scale $S -o $O "$@" 2>&1 | tail -3
