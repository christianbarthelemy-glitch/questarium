#!/usr/bin/env bash
# Fabrique le programme de dessin local de Linux (stable-diffusion.cpp, licence MIT) dans build/dessin :
# sd-cli et ses bibliothèques, pour tous les processeurs et pour les cartes graphiques (Vulkan).
# Besoin de : git, cmake, ninja, un compilateur C++, curl, xz. SANS_VULKAN=1 : processeur seulement.
set -euo pipefail
VERSION=400a53052b71177602590abfb33f8a39829d7d0a
SDK=1.4.328.1
SDK_SHA256=241e75b56c91c0d210ed07a7c638ec05a3e5b0e4c66ba9f0ba0f102d823ad6bf
RACINE="$(cd "$(dirname "$0")/.." && pwd)"
SORTIE="$RACINE/build/dessin"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

git init -q "$TMP/sd"
cd "$TMP/sd"
git remote add origin https://github.com/leejet/stable-diffusion.cpp
git fetch -q --depth 1 origin "$VERSION"
git checkout -q FETCH_HEAD
git submodule update -q --init --recursive --depth 1 ggml thirdparty/libwebp thirdparty/libwebm

OPTIONS=()
if [ -z "${SANS_VULKAN:-}" ]; then
  # Les en-têtes Vulkan et glslc d'Ubuntu 22.04 sont trop anciens.
  curl -fsSL --retry 3 "https://sdk.lunarg.com/sdk/download/$SDK/linux/vulkansdk-linux-x86_64-$SDK.tar.xz" -o "$TMP/sdk.tar.xz"
  echo "$SDK_SHA256  $TMP/sdk.tar.xz" | sha256sum --check
  tar -xJf "$TMP/sdk.tar.xz" -C "$TMP" --no-same-owner
  export VULKAN_SDK="$TMP/$SDK/x86_64"
  export PATH="$VULKAN_SDK/bin:$PATH"
  OPTIONS+=(-DSD_VULKAN=ON -DCMAKE_PREFIX_PATH="$VULKAN_SDK" -DVulkan_INCLUDE_DIR="$VULKAN_SDK/include"
    -DVulkan_LIBRARY="$VULKAN_SDK/lib/libvulkan.so" -DVulkan_GLSLC_EXECUTABLE="$VULKAN_SDK/bin/glslc")
fi

# Bibliothèques séparées : le programme démarre aussi sur un ordinateur sans Vulkan.
cmake -S . -B b -G Ninja -DCMAKE_BUILD_TYPE=Release -DGGML_NATIVE=OFF -DGGML_BACKEND_DL=ON -DGGML_CPU_ALL_VARIANTS=ON \
  -DSD_BUILD_SHARED_LIBS=ON -DSD_BUILD_SHARED_GGML_LIB=ON -DSD_OPENSSL=OFF \
  -DCMAKE_BUILD_WITH_INSTALL_RPATH=ON -DCMAKE_INSTALL_RPATH='$ORIGIN' "${OPTIONS[@]}"
cmake --build b

rm -rf "$SORTIE"
mkdir -p "$SORTIE"
cp -L b/bin/sd-cli b/bin/*.so* "$SORTIE/"
strip --strip-unneeded "$SORTIE"/*
cp LICENSE "$SORTIE/LICENCE-stable-diffusion.cpp.txt"
cp ggml/LICENSE "$SORTIE/LICENCE-ggml.txt"
cp thirdparty/libwebp/COPYING "$SORTIE/LICENCE-libwebp.txt"
cp thirdparty/libwebm/LICENSE.TXT "$SORTIE/LICENCE-libwebm.txt"
du -sh "$SORTIE"
