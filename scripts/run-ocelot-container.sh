#!/usr/bin/env bash
# Run Ocelot inside a container, on a display of your choice.
#
#   scripts/run-ocelot-container.sh                      # web mode on :6080
#   scripts/run-ocelot-container.sh --x11                # host X display
#   scripts/run-ocelot-container.sh --workspace ~/code/p # which tree to open
#   scripts/run-ocelot-container.sh --port 6090          # web mode port
#
# Web mode (the default, and the one for a VPS) puts the editor on a virtual
# display and publishes it as a browser page through noVNC: ssh to the box,
# `ssh -L 6080:localhost:6080 vps`, open http://localhost:6080/vnc.html and
# the full IDE is in the tab -- no X forwarding, no local install.
#
# X11 mode mounts the host's X socket for the common case of a container on
# a desktop that already has a display.
set -euo pipefail
MODE=web
WS="$PWD"
PORT=6080
ARGS=()
while [ $# -gt 0 ]; do
  case "$1" in
    --x11) MODE=x11 ;;
    --web) MODE=web ;;
    --workspace) WS="$2"; shift ;;
    --port) PORT="$2"; shift ;;
    *) ARGS+=("$1") ;;
  esac
  shift
done

REPO=$(cd "$(dirname "$0")/.." && pwd)
IMAGE=ocelot-app
if [ "${OCELOT_REBUILD:-0}" = "1" ]; then
  docker build -f "$REPO/scripts/app-container/Dockerfile" -t "$IMAGE" "$REPO"
else
  docker image inspect "$IMAGE" >/dev/null 2>&1 ||
    docker build -f "$REPO/scripts/app-container/Dockerfile" -t "$IMAGE" "$REPO"
fi

WS=$(cd "$WS" && pwd)
COMMON=(-v "$WS:/work")

if [ "$MODE" = x11 ]; then
  echo "opening $WS on the host X display"
  exec docker run --rm -it "${COMMON[@]}" \
    -e DISPLAY="${DISPLAY:-:0}" \
    -v /tmp/.X11-unix:/tmp/.X11-unix:ro \
    "$IMAGE" bash -c 'exec /usr/local/bin/ocelot /work "$@"' -- "${ARGS[@]}"
fi

echo "web mode: open http://localhost:$PORT/vnc.html (ssh -L $PORT:localhost:$PORT for a remote host)"
exec docker run --rm -it -p "$PORT:6080" "${COMMON[@]}" \
  -e OCELOT_SCREEN="${OCELOT_SCREEN:-1600x900x24}" \
  "$IMAGE" /opt/start-web.sh /work "${ARGS[@]}"
