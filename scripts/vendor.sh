#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
v="$HOME/Library/Caches/gorrion-vendor"
pin=96ec4d9823e9d0211944172da35f9f29134af990
mkdir -p "$v"
cd "$v"
mapa="-ffile-prefix-map=$v/="
if [[ ! -f "$pin.2.ok" || ! -f static/lib/libwhisper.a || ! -f static/include/whisper.h ]]; then
  [[ -d whisper/.git ]] || git clone --depth 1 --branch v1.9.6 https://github.com/ggml-org/whisper.cpp whisper
  [[ $(git -C whisper rev-parse HEAD) == "$pin" ]]
  cmake -S whisper -B build -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_DEPLOYMENT_TARGET=15.0 -DCMAKE_OSX_ARCHITECTURES=arm64 -DBUILD_SHARED_LIBS=OFF -DGGML_METAL_EMBED_LIBRARY=ON -DWHISPER_BUILD_TESTS=OFF -DWHISPER_BUILD_EXAMPLES=OFF -DGGML_OPENMP=OFF -DCMAKE_INSTALL_PREFIX="$v/static" -DCMAKE_C_FLAGS="$mapa" -DCMAKE_CXX_FLAGS="$mapa" -DCMAKE_OBJC_FLAGS="$mapa" -DCMAKE_OBJCXX_FLAGS="$mapa"
  cmake --build build --target install -j 5
  touch "$pin.2.ok"
fi
mkdir -p "$OLDPWD/Vendor/build"
ln -sfn "$v/static/include" "$OLDPWD/Vendor/build/include"
vad="$v/silero.bin"
hash=2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987
if [[ ! -f "$vad" || "$(shasum -a 256 "$vad" | cut -d' ' -f1)" != "$hash" ]]; then
  curl -fsSL --retry 3 https://huggingface.co/ggml-org/whisper-vad/resolve/9ffd54a1e1ee413ddf265af9913beaf518d1639b/ggml-silero-v6.2.0.bin -o "$vad.tmp"
  [[ "$(shasum -a 256 "$vad.tmp" | cut -d' ' -f1)" == "$hash" ]]
  mv "$vad.tmp" "$vad"
fi
