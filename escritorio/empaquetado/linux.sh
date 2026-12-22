#!/bin/bash
set -euo pipefail
aqui="$(cd "$(dirname "$0")" && pwd)"; raiz="$aqui/.."
objetivo="${CARGO_TARGET_DIR:-$raiz/target}"; motor="${GORRION_MOTOR:-$raiz/target/motor}"
salida="${1:-$objetivo/instaladores}"; mkdir -p "$salida"; salida="$(cd "$salida" && pwd)"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$raiz/Cargo.toml" | head -1)"
maquina="$(uname -m)"; [[ $maquina == x86_64 ]] && deb=amd64 || deb=arm64
obra="$(mktemp -d)"; trap 'rm -rf "$obra"' EXIT
r="$obra/raiz"; lib="$r/usr/lib/gorrion"; doc="$r/usr/share/doc/gorrion"
mkdir -p "$r/usr/bin" "$lib" "$doc" "$r/usr/share/"{applications,metainfo}
install -m755 "$objetivo/release/gorrion" "$r/usr/bin/gorrion"
for f in "$motor"/lib/*.so*; do
  n="$(basename "$f")"
  case "$n" in
    libggml-cpu*.so) install -m644 "$f" "$lib/$n" ;;
    *.so.[0-9]) install -m644 "$(realpath "$f")" "$lib/$n" ;;
  esac
done
strip --strip-unneeded "$lib"/*.so*
install -m644 "$motor/silero.bin" "$lib/"
install -m644 "$aqui/app.gorrion.Gorrion.desktop" "$r/usr/share/applications/"
install -m644 "$aqui/app.gorrion.Gorrion.metainfo.xml" "$r/usr/share/metainfo/"
for f in "$aqui"/iconos/*.png; do
  n="$(basename "$f" .png)"
  install -Dm644 "$f" "$r/usr/share/icons/hicolor/${n}x$n/apps/app.gorrion.Gorrion.png"
done
install -Dm644 "$aqui/iconos/simbolico.svg" "$r/usr/share/icons/hicolor/symbolic/apps/app.gorrion.Gorrion-symbolic.svg"
install -m644 "$raiz/../LICENSE.md" "$raiz/../THIRD_PARTY_NOTICES.md" "$doc/"
cp "$doc/LICENSE.md" "$doc/copyright"
python3 "$aqui/licencias.py" "$doc/licencias.txt"

d="$obra/deb"; cp -a "$r" "$d"; mkdir "$d/DEBIAN"
cat > "$d/DEBIAN/control" <<FIN
Package: gorrion
Version: $version
Architecture: $deb
Maintainer: SOV VENTURES <https://github.com/rubensovgv/gorrion/issues>
Homepage: https://gorrion.app
Section: sound
Priority: optional
Installed-Size: $(du -sk "$r" | cut -f1)
Depends: libc6 (>= 2.35), libgcc-s1, libstdc++6, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0
Recommends: fontconfig, pipewire-pulse | pulseaudio, xdg-desktop-portal, gnome-keyring | kwalletmanager | keepassxc
Description: Speak and it types in any app
 Dictation that runs on your computer. No account and no subscription.
FIN
dpkg-deb --root-owner-group -Zxz --build "$d" "$salida/gorrion_${version}_$deb.deb" >/dev/null

cat > "$obra/gorrion.spec" <<FIN
Name: gorrion
Version: $version
Release: 1
Summary: Speak and it types in any app
License: LicenseRef-PolyForm-Noncommercial-1.0.0
URL: https://gorrion.app
AutoReqProv: no
Requires: libc.so.6(GLIBC_2.35)(64bit) libstdc++.so.6()(64bit) libgcc_s.so.1()(64bit)
Requires: libX11.so.6()(64bit) libX11-xcb.so.1()(64bit) libxcb.so.1()(64bit) libXcursor.so.1()(64bit) libXi.so.6()(64bit)
Requires: libxkbcommon.so.0()(64bit) libxkbcommon-x11.so.0()(64bit) libwayland-client.so.0()(64bit)
Recommends: fontconfig xdg-desktop-portal
%description
Dictation that runs on your computer. No account and no subscription.
%install
cp -a $r/. %{buildroot}/
%files
/usr/bin/gorrion
/usr/lib/gorrion
/usr/share/applications/app.gorrion.Gorrion.desktop
/usr/share/metainfo/app.gorrion.Gorrion.metainfo.xml
/usr/share/icons/hicolor/*/apps/app.gorrion.Gorrion.png
/usr/share/icons/hicolor/symbolic/apps/app.gorrion.Gorrion-symbolic.svg
/usr/share/doc/gorrion
FIN
rpmbuild -bb --quiet --define "_topdir $obra/rpm" --define "_build_id_links none" --define "__strip /bin/true" --define "_binary_payload w19.zstdio" "$obra/gorrion.spec"
cp "$obra"/rpm/RPMS/*/*.rpm "$salida/"

for n in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1 libX11-xcb.so.1 libXcursor.so.1 libXi.so.6 libXrender.so.1 libXfixes.so.3 libXext.so.6; do
  cp -L "$(ldconfig -p | awk -v n="$n" '$1 == n { print $NF; exit }')" "$lib/"
done
{
  for n in "$lib"/lib{xkb,xcb,X}*.so.*; do
    p="$(basename "$n")"; q="$(dpkg -S "*/$p" 2>/dev/null | head -1 | cut -d: -f1)"
    [[ -f "/usr/share/doc/$q/copyright" ]] || { echo "Falta la licencia de $p" >&2; exit 1; }
    printf '\n%80s\n\n%s\n\n' "" "$p" | tr ' ' -; cat "/usr/share/doc/$q/copyright"
  done
  printf '\n%80s\n\n' "" | tr ' ' -; printf 'type2-runtime\nhttps://github.com/AppImage/type2-runtime\n\n'
  curl -fsSL --retry 3 https://raw.githubusercontent.com/AppImage/type2-runtime/20251108/LICENSE
} >> "$r/usr/share/doc/gorrion/licencias.txt"
ln -s usr/bin/gorrion "$r/AppRun"
ln -s usr/share/applications/app.gorrion.Gorrion.desktop "$r/"
cp "$aqui/iconos/256.png" "$r/app.gorrion.Gorrion.png"; ln -s app.gorrion.Gorrion.png "$r/.DirIcon"
declare -A sumas=([x86_64]=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d [aarch64]=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444)
curl -fsSL --retry 3 -o "$obra/arranque" "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-$maquina"
echo "${sumas[$maquina]}  $obra/arranque" | sha256sum -c --quiet
mksquashfs "$r" "$obra/imagen" -root-owned -noappend -comp zstd -Xcompression-level 19 -quiet -no-progress
cat "$obra/arranque" "$obra/imagen" > "$salida/Gorrion-$version-$maquina.AppImage"
chmod 755 "$salida/Gorrion-$version-$maquina.AppImage"
ls -l "$salida"
