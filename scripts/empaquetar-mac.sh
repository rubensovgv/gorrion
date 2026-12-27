#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
app=$(scripts/build-app.sh | tail -1)
[[ -d "$app" ]]
version=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" support/Info.plist)
# SEGURIDAD: lo que se publica no lleva rutas del equipo que lo compila.
if [[ $(strings -a "$app/Contents/MacOS/Gorrion" | grep -c "/Users/") != 0 ]]; then
  echo "El binario lleva rutas de este equipo. Borra ~/Library/Caches/gorrion-vendor y vuelve a compilar." >&2
  exit 1
fi
salida="$(dirname "$app")/Gorrion-$version-mac-arm64.dmg"
tmp=$(mktemp -d)
punto=
trap '[[ -z "$punto" ]] || hdiutil detach "$punto" -quiet || true; rm -rf "$tmp"' EXIT
mkdir "$tmp/disco"
ditto "$app" "$tmp/disco/Gorrión.app"
ln -s /Applications "$tmp/disco/Applications"
rm -f "$salida"
hdiutil create -volname "Gorrión" -srcfolder "$tmp/disco" -fs HFS+ -format UDZO "$salida" >/dev/null
punto="$tmp/montado"
mkdir "$punto"
hdiutil attach "$salida" -nobrowse -readonly -mountpoint "$punto" >/dev/null
codesign --verify --deep --strict "$punto/Gorrión.app"
hdiutil detach "$punto" -quiet
punto=
echo "$salida"
