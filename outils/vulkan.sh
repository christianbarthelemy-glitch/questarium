#!/usr/bin/env bash
# Télécharge de quoi compiler llama.cpp pour les puces graphiques (Vulkan) dans <dossier>, et écrit
# les variables à poser. Inutile si le système est récent : apt install glslc libvulkan-dev spirv-headers.
# Usage : outils/vulkan.sh <dossier> >> "$GITHUB_ENV"
set -euo pipefail
# Les mêmes que dans dessinateur-linux.sh.
SDK=1.4.328.1
SDK_SHA256=241e75b56c91c0d210ed07a7c638ec05a3e5b0e4c66ba9f0ba0f102d823ad6bf
DOSSIER="${1:?dossier}"
mkdir -p "$DOSSIER"
DOSSIER="$(cd "$DOSSIER" && pwd)"
curl -fsSL --retry 3 "https://sdk.lunarg.com/sdk/download/$SDK/linux/vulkansdk-linux-x86_64-$SDK.tar.xz" -o "$DOSSIER/sdk.tar.xz"
echo "$SDK_SHA256  $DOSSIER/sdk.tar.xz" | sha256sum --check >&2
tar -xJf "$DOSSIER/sdk.tar.xz" -C "$DOSSIER" --no-same-owner
rm "$DOSSIER/sdk.tar.xz"
V="$DOSSIER/$SDK/x86_64"
echo "VULKAN_SDK=$V"
echo "CMAKE_PREFIX_PATH=$V"
echo "PATH=$V/bin:$PATH"
