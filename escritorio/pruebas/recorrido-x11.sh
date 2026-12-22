#!/bin/bash
set -uo pipefail
aqui="$(cd "$(dirname "$0")" && pwd)"
salida="${1:?carpeta}"; mkdir -p "$salida"; salida="$(cd "$salida" && pwd)"
bin="${CARGO_TARGET_DIR:-$aqui/../target}/release/examples/prueba"
motor="${GORRION_MOTOR:-$aqui/../target/motor}"
modelo="${GORRION_MODELO:-$aqui/../target/modelos/ggml-parakeet-tdt-0.6b-v3-q8_0.bin}"
. "$aqui/x11.sh"
datos="$(mktemp -d)"; nota="$datos/nota.txt"; term="$datos/term.txt"
mkdir -p "$datos/Models/parakeetV3"; ln -s "$(realpath "$modelo")" "$datos/Models/parakeetV3/"
pkill -x gedit; pkill -x xterm; sleep 0.3
gedit --standalone "$nota" >/dev/null 2>&1 & editor=$!
for _ in $(seq 60); do w=$(xdotool search --onlyvisible --class gedit 2>/dev/null | tail -1); [[ -n "$w" ]] && break; sleep 0.2; done
sleep 1; xdotool windowactivate --sync "$w"
"$bin" "$datos" 40 > "$salida/registro.txt" 2>&1 & app=$!
sleep 3
xdotool keydown ctrl keydown space
paplay --device=voz "$motor/voz.wav" &
sleep 5; import -window root "$salida/isla.png"; foco=$(xdotool getactivewindow getwindowname)
sleep 7; xdotool keyup space keyup ctrl
sleep 3; xdotool key ctrl+s; sleep 0.7; import -window root "$salida/pegado.png"
xterm -e bash -c "read -r l; printf '%s\n' \"\$l\" > '$term'" & sleep 1.5
xdotool key ctrl+space; sleep 0.8; paplay --device=voz "$motor/voz.wav"; xdotool key ctrl+space; sleep 3
xdotool key Return; sleep 0.3
wait "$app"; kill "$editor" 2>/dev/null
cat "$salida/registro.txt"
fallos=0
comprobar() { if [[ "$2" == *"$3"* ]]; then echo "bien · $1"; else echo "MAL · $1: «$2»"; fallos=1; fi; }
comprobar "el foco sigue en el editor con la isla delante" "$foco" gedit
comprobar "pega en el editor" "$(cat "$nota" 2>/dev/null)" "ask what you can do for your country"
comprobar "pega en el terminal" "$(cat "$term" 2>/dev/null)" "ask what you can do for your country"
exit $fallos
