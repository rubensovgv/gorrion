#!/bin/bash
set -euo pipefail
umask 077
dir="$HOME/Library/Application Support/Gorrion-firma"
kc="$dir/firma.keychain-db"
if [[ -e "$dir" ]]; then
  if [[ -s "$kc" && -s "$dir/clave" && -s "$dir/cert.pem" ]]; then exit 0; fi
  echo "Firma local incompleta. Recupera la identidad original." >&2
  exit 1
fi
mkdir -p "$(dirname "$dir")"
mkdir "$dir"
cd "$dir"
tmp=$(mktemp -d "$dir/tmp.XXXXXX")
lista=
trap 'rm -rf "$tmp"; [[ -n "$lista" ]] || rm -rf "$dir"' EXIT
/usr/bin/openssl rand -hex 24 > clave
cp clave "$tmp/clave"
cat > "$tmp/ext.cnf" <<'CONFIG'
[req]
prompt=no
distinguished_name=name
x509_extensions=signing
[name]
CN=Gorrion Local
[signing]
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
extendedKeyUsage=critical,codeSigning
CONFIG
/usr/bin/openssl req -new -x509 -newkey rsa:3072 -days 3650 -config "$tmp/ext.cnf" -keyout "$tmp/key.pem" -passout file:clave -out cert.pem
/usr/bin/openssl pkcs12 -export -in cert.pem -inkey "$tmp/key.pem" -passin file:clave -passout file:"$tmp/clave" -out "$tmp/identidad.p12"
swift - "$kc" <<'SWIFT'
import Foundation
import Security
let password = try String(contentsOfFile:"clave",encoding:.utf8).trimmingCharacters(in:.newlines)
var keychain:SecKeychain?
let status=password.withCString{SecKeychainCreate(CommandLine.arguments[1],UInt32(password.utf8.count),$0,false,nil,&keychain)}
guard status==errSecSuccess else{exit(1)}
SWIFT
security unlock-keychain -p "$(cat clave)" "$kc"
security import "$tmp/identidad.p12" -k "$kc" -P "$(cat clave)" -T /usr/bin/codesign >/dev/null
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$(cat clave)" "$kc" >/dev/null
lista=1
