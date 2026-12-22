#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/vendor.sh
build="$HOME/Library/Caches/gorrion-build"
swift build --scratch-path "$build" -c release --arch arm64 --product Gorrion
bin=$(swift build --scratch-path "$build" -c release --arch arm64 --show-bin-path)
app="$build/Gorrión.app"
contents="$app/Contents"
res="$contents/Resources"
rm -rf "$app"
mkdir -p "$contents/MacOS" "$res"/{es,en}.lproj
cp "$bin/Gorrion" "$contents/MacOS/"
strip -x "$contents/MacOS/Gorrion"
cp support/Info.plist "$contents/"
cp "$HOME/Library/Caches/gorrion-vendor/silero.bin" "$res/"
for bundle in "$bin"/*.bundle; do
  [[ ! -d "$bundle" ]] || ditto "$bundle" "$res/$(basename "$bundle")"
done
icon=Sources/Gorrion/Resources/Gorrion.icns
[[ ! -f "$icon" ]] || cp "$icon" "$res/"
rm -f "$res"/*.bundle/Contents/Resources/Resources/Gorrion.icns
echo '"NSMicrophoneUsageDescription" = "Gorrión usa el micrófono para transcribir lo que dictas.";' > "$res/es.lproj/InfoPlist.strings"
echo '"NSMicrophoneUsageDescription" = "Gorrión uses the microphone to transcribe your dictation.";' > "$res/en.lproj/InfoPlist.strings"
xattr -cr "$app"
scripts/firma-local.sh
dir="$HOME/Library/Application Support/Gorrion-firma"
kc="$dir/firma.keychain-db"
security unlock-keychain -p "$(cat "$dir/clave")" "$kc"
identity=$(/usr/bin/openssl x509 -in "$dir/cert.pem" -noout -fingerprint -sha1 | cut -d= -f2 | tr -d :)
[[ "$identity" =~ ^[0-9A-Fa-f]{40}$ ]]
codesign --force --options runtime --entitlements support/Gorrion.entitlements --keychain "$kc" --sign "$identity" "$app"
codesign --verify --deep --strict "$app"
if [[ "${1:-}" == --install ]]; then
  staging=$(mktemp -d /Applications/.gorrion.XXXXXX)
  ditto "$app" "$staging/Gorrión.app"
  codesign --verify --strict "$staging/Gorrión.app"
  if [[ -d /Applications/Gorrión.app ]]; then mv /Applications/Gorrión.app "$staging/old.app"; fi
  if ! mv "$staging/Gorrión.app" /Applications/; then
    [[ ! -d "$staging/old.app" ]] || mv "$staging/old.app" /Applications/Gorrión.app
    exit 1
  fi
  rm -rf "$staging"
fi
echo "$app"
