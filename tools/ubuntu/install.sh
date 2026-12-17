#!/bin/bash
# Pacchetti per compilare Fantino su Ubuntu 24.04 e per provarlo in un desktop XFCE. Da eseguire come root.
set -e
export DEBIAN_FRONTEND=noninteractive
# Un download fermo viene interrotto e ripreso.
OPTS="-o Acquire::Retries=5 -o Acquire::http::Timeout=10 -o Acquire::http::Pipeline-Depth=0 -o Dpkg::Use-Pty=0"
apt-get $OPTS update
apt-get $OPTS install -y --no-install-recommends \
  build-essential pkg-config curl ca-certificates git file \
  libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev \
  xfce4 xfce4-terminal dbus-x11 adwaita-icon-theme xdg-desktop-portal-gtk \
  xserver-xephyr xdotool imagemagick fonts-jetbrains-mono fonts-inter
echo FINITO
