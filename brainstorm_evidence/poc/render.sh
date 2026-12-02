#!/bin/bash
# render.sh <outdir> <frames> <game args...>
# Runs the game off screen (gamescope, headless) from the feature-fx-bake worktree in test mode
# with no weapons and a fixed seed, and writes every frame as <outdir>/f########.png at 60 fps.
# The same arguments give the same frames, run after run.
set -u
out=$1; n=$2; shift 2
mkdir -p "$out"
cd /home/griizz/.herdr/worktrees/vsurrivor+towerdefense/feature-fx-bake
timeout 300 gamescope --backend headless -W 1280 -H 720 -r 60 -- godot --path godot --windowed --resolution 1280x720 \
  --write-movie "$out/f.png" --fixed-fps 60 --quit-after "$n" -- --test --loadout=empty --seed=7 "$@" 2>&1 \
  | grep "ERROR\|unknown\|panic" | grep -v -i "wayland\|resources still"
echo "frames: $(ls "$out" | grep -c png)"
