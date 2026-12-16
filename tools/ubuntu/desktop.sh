#!/bin/bash
# Apre il desktop XFCE in una finestra di Windows, tramite WSLg.
export DISPLAY=:0
Xephyr :5 -screen "${1:-1600x900}" -resizeable -title "Ubuntu (XFCE)" &
for _ in $(seq 50); do [ -S /tmp/.X11-unix/X5 ] && break; sleep 0.1; done
unset WAYLAND_DISPLAY
export DISPLAY=:5 GDK_BACKEND=x11 XDG_SESSION_TYPE=x11
exec dbus-launch --exit-with-session startxfce4
