#!/bin/sh
# Boot a virtual display, share it over VNC, and publish a web endpoint:
# the editor runs on :99, x11vnc serves it on 5900, and websockify turns
# that into a browser page on 6080 (/vnc.html). Any machine that can reach
# the port -- typically through `ssh -L 6080:localhost:6080 vps` -- gets
# the full editor in a browser tab.
set -eu

Xvfb :99 -screen 0 "${OCELOT_SCREEN:-1600x900x24}" >/dev/null 2>&1 &
sleep 2

x11vnc -display :99 -forever -shared -rfbport 5900 -nopw -quiet &
python /opt/novnc/utils/websockify --web=/opt/novnc 0.0.0.0:6080 localhost:5900 &

# Arguments are workspace and files, exactly as on the desktop:
#   docker run ... ocelot-app /work /work/src/main.rs
if [ "$#" -eq 0 ]; then
    exec /usr/local/bin/ocelot
fi
exec /usr/local/bin/ocelot "$@"
