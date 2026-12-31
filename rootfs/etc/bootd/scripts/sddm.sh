# graphical login (only with the sddm package: the desktop ISO, or desktop-install)
test -x /usr/bin/sddm || exit 0
test -e /etc/sddm.conf.d/10-freetnu.conf || exit 0
# the sddm package's own PAM files expect Linux (pam_unix, elogind): use FreeTNU's
for f in /usr/share/freetnu/pam.d/*; do cp "$f" /etc/pam.d/; done
# touchpad: tap to click and two-finger scrolling by default (libinput turns
# tapping off on clickpads; KWin reads per-device defaults from kcminputrc,
# which users override in System Settings)
pad=$(cat /sys/class/input/event3/device/name 2>/dev/null)
if [ -n "$pad" ]; then
    mkdir -p /etc/xdg
    grep -q "$pad" /etc/xdg/kcminputrc 2>/dev/null || printf '\n[Libinput][0][0][%s]\nTapToClick=true\nTapDragLock=false\nScrollTwoFinger=true\n' "$pad" >> /etc/xdg/kcminputrc
fi
# the greeter speaks the language of the system
if [ -r /etc/locale.conf ]; then . /etc/locale.conf; export LANG; fi
# What draws the desktop (KWin) and plays the sound (PipeWire) ask to go before
# programs that compute, and stutter beside those when it is refused. The login
# screen and the sessions inherit this limit; the kernel keeps 5 % of the time
# for the others whatever they do
ulimit -r 20
ulimit -e 31
# 10-freetnu.conf draws the login screen with the processor. Where invidio
# found a GPU driver for the sessions, let the login screen use it too.
o=/etc/sddm.conf.d/15-freetnu-gpu.conf
rm -f $o
if [ -r /run/invidio/env.sh ] && ! grep -q '^export LIBGL_ALWAYS_SOFTWARE' /run/invidio/env.sh; then
    cat > $o <<'END'
[General]
GreeterEnvironment=QT_WAYLAND_SHELL_INTEGRATION=layer-shell,QT_QPA_PLATFORM=wayland,XCURSOR_THEME=breeze_cursors

[Wayland]
CompositorCommand=env XCURSOR_THEME=breeze_cursors kwin_wayland --drm --no-global-shortcuts --no-kactivities --no-lockscreen
END
fi
# wait for tnu-logind on the system bus
sleep 2
exec /usr/bin/sddm
