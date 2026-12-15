#!/usr/bin/env bash
# Record a real screen recording of a scripted demo sequence.
#
#   scripts/record-demo.sh <sequence> <workspace-dir> <out.mp4> [seconds] [fps]
#
# The app drives its own UI under --demo (fullscreen so the capture is the
# app alone); grim pipes raw ppm frames straight into ffmpeg, which is six
# times faster per frame than encoding png on the way.
set -euo pipefail
SEQ="$1"; DIR="$2"; OUT="$3"; SECS="${4:-15}"; FPS="${5:-8}"
# This box is a 3440x1440 ultrawide with a second 1920x1080 panel stacked
# below it; grim captures every output, so crop to the app's own display.
CROP="${6:-3440x1440+0+0}"
# ffmpeg's crop filter wants w:h:x:y, not WxH+X+Y.
CROPFF=$(printf '%s' "$CROP" | sed 's/x/ /; s/+/ /g' | tr ' ' ':' | sed 's/:$//')
SLEEP=$(python3 -c "print(max(0.0, 1/$FPS - 0.10))")
export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-1}"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
./target/release/ocelot_editor --demo "$SEQ" "$DIR" > /dev/null 2>&1 &
APP=$!
sleep 2 # let the window appear before the first frame
END=$(( $(date +%s) + SECS ))
(
  while [ "$(date +%s)" -lt "$END" ] && kill -0 "$APP" 2>/dev/null; do
    grim -t ppm -
    sleep "$SLEEP"
  done
) | ffmpeg -y -loglevel error -f image2pipe -vcodec ppm -framerate "$FPS" -i - \
  -vf "crop=${CROPFF},scale=trunc(iw/2)*2:trunc(ih/2)*2" -c:v libx264 -pix_fmt yuv420p -crf 23 "$OUT"
kill "$APP" 2>/dev/null || true
wait "$APP" 2>/dev/null || true
echo "recorded $OUT"