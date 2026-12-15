# Ocelot runtime image: the editor plus everything a GUI needs on a server.
#
# Two stages on the same rolling Arch base as the dev box (glibc and OpenSSL
# sonames must match what the binary was linked against): a builder with the
# rust toolchain, and a runtime with the X libraries, a virtual display, a VNC
# server and a browser-facing websockify endpoint so the editor can be used
# from any machine over SSH without X forwarding.
FROM archlinux AS builder
RUN pacman -Sy --noconfirm archlinux-keyring && pacman -Sy --noconfirm rust base-devel pkgconf openssl && \
    rm -rf /var/cache/pacman/pkg
WORKDIR /build
COPY . .
RUN cargo build --release

FROM archlinux
RUN pacman -Sy --noconfirm archlinux-keyring && \
    pacman -Sy --noconfirm xorg-server-xvfb x11vnc python python-pip git openssl \
    libx11 libxkbcommon libxkbcommon-x11 libxcb libxcursor libxrandr libxi \
    ttf-dejavu && \
    rm -rf /var/cache/pacman/pkg
# noVNC has no Arch package; its proxy script needs the websockify module.
RUN git clone --depth 1 https://github.com/novnc/noVNC /opt/novnc && \
    pip install --break-system-packages --no-cache-dir websockify
COPY --from=builder /build/target/release/ocelot_editor /usr/local/bin/ocelot
COPY scripts/app-container/start-web.sh /opt/start-web.sh
RUN chmod +x /opt/start-web.sh
ENV DISPLAY=:99
EXPOSE 6080
CMD ["/opt/start-web.sh"]
