# Capture environment for the demo recordings: a throwaway Arch container with
# its own Xvfb display, so recording a session never touches the host screen.
# The host is CachyOS (glibc 2.44, OpenSSL 4 sonames), which rules out the
# common base images; the rolling Arch image matches the host's libraries.
FROM archlinux
RUN pacman -Sy --noconfirm archlinux-keyring && \
    pacman -Sy --noconfirm xorg-server-xvfb ffmpeg libx11 libxkbcommon \
    libxkbcommon-x11 libxcb libxcursor libxrandr libxi ttf-dejavu && \
    rm -rf /var/cache/pacman/pkg
ENV DISPLAY=:99
CMD ["bash"]
