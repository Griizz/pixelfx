#!/bin/bash
# run.sh <outdir|-> <frames> <game args...>: runs the game offscreen; with an outdir, writes its frames there.
cd /home/griizz/.herdr/worktrees/vsurrivor+towerdefense/feature-fx-bake
d=$1; n=$2; shift 2
movie=(); [ "$d" != - ] && { rm -rf /tmp/fxbake/$d; mkdir -p /tmp/fxbake/$d; movie=(--write-movie /tmp/fxbake/$d/f.png --fixed-fps 60); }
timeout 300 gamescope --backend headless -W 1280 -H 720 -r 60 -- godot --path godot --windowed --resolution 1280x720 "${movie[@]}" --quit-after $n -- --test --fx-stats "$@" 2>&1 | grep "^fx:\|ERROR\|   at:\|panic\|unknown\|leaked" | grep -v -i "wayland" 
echo "== exit: ${PIPESTATUS[0]}"
