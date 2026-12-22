#!/bin/bash
export DISPLAY=${GORRION_PANTALLA:-:9}
export XDG_RUNTIME_DIR=/tmp/run${DISPLAY#:} XDG_CURRENT_DESKTOP=openbox
unset WAYLAND_DISPLAY
mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
if ! xdpyinfo >/dev/null 2>&1; then
  Xvfb $DISPLAY -screen 0 1280x800x24 +extension RANDR >/dev/null 2>&1 &
  for _ in $(seq 50); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.1; done
  setxkbmap us
  openbox >/dev/null 2>&1 &
  for _ in $(seq 50); do xprop -root _NET_SUPPORTING_WM_CHECK 2>/dev/null | grep -q "window id" && break; sleep 0.1; done
  picom --backend xrender >/dev/null 2>&1 &
fi
export DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"
[[ -S "$XDG_RUNTIME_DIR/bus" ]] || dbus-daemon --session --address="$DBUS_SESSION_BUS_ADDRESS" --fork
if ! pactl info >/dev/null 2>&1; then
  pulseaudio -D --exit-idle-time=-1 --disallow-exit -n \
    -L "module-native-protocol-unix" -L "module-null-sink sink_name=altavoz" \
    -L "module-null-sink sink_name=voz" \
    -L "module-remap-source master=voz.monitor source_name=micro source_properties=device.description=Micro" >/dev/null 2>&1
  pactl set-default-sink altavoz
  pactl set-default-source micro
  parec -d micro --latency-msec=20 >/dev/null 2>&1 &
fi
