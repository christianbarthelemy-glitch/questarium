#!/usr/bin/env bash
# Fabrique le moteur du paysage en trois dimensions : Godot 4.7.2 (licence MIT), à partir du code
# officiel, sans aucune modification, avec seulement ce dont le paysage a besoin.
#   moteur.sh linux            build/moteur3d/linux/paysage-moteur
#   moteur.sh ipad             build/moteur3d/ipad/libgodot.a (sur un Mac)
#   moteur.sh simulateur       build/moteur3d/simulateur/libgodot.a (sur un Mac, selon son processeur)
# Besoin de : git, python3, un compilateur C++. CODE=dossier : code de Godot déjà présent.
set -euo pipefail
ETIQUETTE=4.7.2-stable
VERSION=ed1daf0bf
SORTE="${1:?linux, ipad ou simulateur}"
RACINE="$(cd "$(dirname "$0")/../.." && pwd)"
SORTIE="$RACINE/build/moteur3d/$SORTE"
CODE="${CODE:-$RACINE/build/moteur3d/godot}"

if [ ! -d "$CODE/.git" ]; then
  git clone -q --depth 1 --branch "$ETIQUETTE" https://github.com/godotengine/godot "$CODE"
fi
cd "$CODE"
[[ "$(git rev-parse HEAD)" == "$VERSION"* ]] || { echo "Ce n'est pas le code attendu : $(git rev-parse HEAD)" >&2; exit 1; }
command -v scons >/dev/null || python3 -m pip install --quiet --break-system-packages "scons==4.9.1" || python3 -m pip install --quiet "scons==4.9.1"

OPTIONS=(target=template_release production=no lto=none debug_symbols=no disable_path_overrides=no disable_physics_2d=yes disable_physics_3d=yes
  disable_navigation_2d=yes disable_navigation_3d=yes disable_xr=yes)
# Ni réseau distant, ni sons, ni modèles importés : le paysage est calculé.
for m in astcenc basis_universal bcdec betsy bmp camera csg cvtt dds enet etcpak fbx gltf gridmap hdr interactive_music jolt_physics \
  godot_physics_2d godot_physics_3d jsonrpc ktx lightmapper_rd mbedtls meshoptimizer mobile_vr mono mp3 msdfgen multiplayer navigation_2d navigation_3d \
  objectdb_profiler ogg openxr raycast text_server_adv tga theora tinyexr upnp vhacd visual_shader vorbis webrtc websocket webxr xatlas_unwrap; do
  OPTIONS+=("module_${m}_enabled=no")
done
OPTIONS+=(module_text_server_fb_enabled=yes)
mkdir -p "$SORTIE"
COEURS="$(nproc 2>/dev/null || sysctl -n hw.ncpu)"
case "$SORTE" in
  linux)
    scons -j"$COEURS" platform=linuxbsd optimize=speed_trace "${OPTIONS[@]}" speechd=no accesskit=no ${SCONS_EN_PLUS:-}
    f="$(ls bin/godot.linuxbsd.template_release.* | head -1)"
    strip "$f" -o "$SORTIE/paysage-moteur"
    ;;
  ipad)
    scons -j"$COEURS" platform=ios arch=arm64 optimize=speed_trace "${OPTIONS[@]}" metal=yes vulkan=no opengl3=yes ${SCONS_EN_PLUS:-}
    cp bin/libgodot.ios.template_release.arm64.a "$SORTIE/libgodot.a"
    ;;
  simulateur)
    scons -j"$COEURS" platform=ios simulator=yes arch="$(uname -m)" optimize=speed_trace "${OPTIONS[@]}" metal=no vulkan=no opengl3=yes ${SCONS_EN_PLUS:-}
    cp bin/libgodot.ios.template_release.*.simulator.a "$SORTIE/libgodot.a"
    ;;
  *) echo "Sorte inconnue : $SORTE" >&2; exit 1 ;;
esac
cp LICENSE.txt "$SORTIE/LICENCE-godot.txt"
cp COPYRIGHT.txt "$SORTIE/LICENCES-godot-et-tiers.txt"
ls -la "$SORTIE"
