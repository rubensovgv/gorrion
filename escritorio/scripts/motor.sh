#!/bin/bash
set -euo pipefail
raiz="$(cd "$(dirname "$0")/.." && pwd)"
destino="${GORRION_MOTOR:-$raiz/target/motor}"
pin=96ec4d9823e9d0211944172da35f9f29134af990
receta="$pin-4"
hilos="${HILOS:-$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 4)}"
[[ -f "$destino/$receta.ok" ]] && exit 0
obra="${GORRION_OBRA:-$destino-obra}"
mkdir -p "$destino"/{include,lib} "$obra"
if [[ ! -d "$obra/whisper/.git" ]]; then
  git init -q "$obra/whisper"
  git -C "$obra/whisper" remote add origin https://github.com/ggml-org/whisper.cpp
fi
git -C "$obra/whisper" fetch -q --depth 1 origin "$pin"
git -C "$obra/whisper" -c advice.detachedHead=false checkout -q --force "$pin"
cmake -S "$obra/whisper" -B "$obra/build" -DCMAKE_BUILD_TYPE=Release \
  -DBUILD_SHARED_LIBS=ON -DGGML_BACKEND_DL=ON -DGGML_CPU_ALL_VARIANTS=ON -DGGML_NATIVE=OFF \
  -DGGML_OPENMP=OFF -DGGML_METAL=OFF -DGGML_BLAS=OFF -DGGML_CCACHE=OFF \
  -DWHISPER_BUILD_TESTS=OFF -DWHISPER_BUILD_EXAMPLES=OFF -DWHISPER_BUILD_SERVER=OFF \
  -DCMAKE_BUILD_WITH_INSTALL_RPATH=ON -DCMAKE_INSTALL_RPATH="${GORRION_RPATH:-\$ORIGIN}" ${GORRION_CMAKE:-}
cmake --build "$obra/build" --config Release -j "$hilos"
cp "$obra/whisper/samples/jfk.wav" "$destino/voz.wav"
cp "$obra/whisper/LICENSE" "$destino/LICENSE-whisper.txt"
cp "$obra"/whisper/include/*.h "$obra"/whisper/ggml/include/*.h "$destino/include/"
if [[ "${OS:-}" == Windows_NT ]]; then
  find "$obra/build" -path '*Release*' \( -name '*.dll' -o -name '*.lib' \) -exec cp {} "$destino/lib/" \;
else
  find "$obra/build" \( -name 'lib*.so*' -o -name 'lib*.dylib' \) -exec cp -RP {} "$destino/lib/" \;
fi
silero="$destino/silero.bin"
curl -fsSL --retry 3 -o "$silero" https://huggingface.co/ggml-org/whisper-vad/resolve/9ffd54a1e1ee413ddf265af9913beaf518d1639b/ggml-silero-v6.2.0.bin
suma="$( (sha256sum "$silero" 2>/dev/null || shasum -a 256 "$silero") | cut -d' ' -f1 | tr -d '\\')"
[[ "$suma" == 2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987 ]]
touch "$destino/$receta.ok"
