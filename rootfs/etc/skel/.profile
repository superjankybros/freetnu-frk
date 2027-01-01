if [ "$TTY" = "tty1" ] && [ "$USER" != "root" ] && [ -x /usr/bin/sway ] && [ -z "$WAYLAND_DISPLAY" ]; then
  export XDG_RUNTIME_DIR="/run/user/$(id -u)"
  mkdir -p "$XDG_RUNTIME_DIR"
  chmod 700 "$XDG_RUNTIME_DIR"
  export XDG_CURRENT_DESKTOP=sway
  export XDG_SESSION_TYPE=wayland
  exec dbus-run-session /usr/bin/sway
fi
