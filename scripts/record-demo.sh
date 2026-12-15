#!/usr/bin/env bash
# Record a real screen recording of a scripted demo sequence.
#
#   scripts/record-demo.sh <sequence> <workspace-dir> <out.mp4> [seconds] [fps]
#
# The app drives its own UI under --demo (fullscreen, so the capture is the
# app alone). The capture runs inside a throwaway container with its own Xvfb
# display (scripts/rec-container/Dockerfile): recording on the session's real
# Wayland screen was unstable — the app self-exited under load and the X11
# path captured a black root — while a containerized X11 session is
# deterministic and never touches the screen the user is working on.
set -euo pipefail
SEQ="${1:?usage: record-demo.sh <sequence> <workspace-dir> <out.mp4> [seconds] [fps]}"
DIR="${2:?missing workspace dir}"
OUT="${3:?missing output mp4}"
SECS="${4:-16}"
FPS="${5:-8}"
W="${6:-1600}"
H="${7:-900}"

REPO=$(cd "$(dirname "$0")/.." && pwd)
IMAGE=ocelot-vm
docker image inspect "$IMAGE" >/dev/null 2>&1 ||
  docker build -q -t "$IMAGE" "$REPO/scripts/rec-container" >/dev/null

OUTDIR=$(cd "$(dirname "$OUT")" && pwd)
NAME=$(basename "$OUT")

docker run --rm \
  -e HOME=/tmp \
  -v "$REPO":/src:ro \
  -v "$OUTDIR":/out \
  "$IMAGE" bash -ec "
    Xvfb :99 -screen 0 ${W}x${H}x24 >/dev/null 2>&1 &
    sleep 2
    /src/target/release/ocelot_editor --demo \"$SEQ\" /src >/out/demo-stderr.log 2>&1 &
    APP=\$!
    sleep 2
    ffmpeg -y -loglevel error -f x11grab -framerate \"$FPS\" -video_size ${W}x${H} \
      -i :99 -t \"$SECS\" /out/$NAME
    kill \$APP 2>/dev/null || true
  "
echo "recorded $OUT (stderr in $OUTDIR/demo-stderr.log)"
