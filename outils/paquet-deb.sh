#!/usr/bin/env bash
# Fabrique un paquet .deb (Ubuntu, Debian, Mint) à partir de « flutter build linux --release ».
# Usage : outils/paquet-deb.sh <version>
set -euo pipefail
VERSION="${1:?version}"
RACINE="$(cd "$(dirname "$0")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
PAQ="$TMP/questarium_${VERSION}_amd64"

mkdir -p "$PAQ/DEBIAN" "$PAQ/opt/questarium" "$PAQ/usr/bin" \
  "$PAQ/usr/share/applications" "$PAQ/usr/share/icons/hicolor/512x512/apps"
cp -r "$RACINE/build/linux/x64/release/bundle"/. "$PAQ/opt/questarium/"
# Programme de dessin fabriqué par outils/dessinateur-linux.sh, s'il est là.
if [ -x "$RACINE/build/dessin/sd-cli" ]; then cp -r "$RACINE/build/dessin" "$PAQ/opt/questarium/dessin"; fi
# Programme du paysage en trois dimensions (outils/moteur3d), s'il est là.
if [ -x "$RACINE/build/moteur3d/linux/paysage-moteur" ]; then
  mkdir -p "$PAQ/opt/questarium/paysage"
  cp "$RACINE/build/moteur3d/linux"/* "$PAQ/opt/questarium/paysage/"
  "$RACINE/outils/moteur3d/emballer.sh" "$PAQ/opt/questarium/paysage/pays.zip"
fi
ln -s /opt/questarium/questarium "$PAQ/usr/bin/questarium"
cp "$RACINE/assets/icone.png" "$PAQ/usr/share/icons/hicolor/512x512/apps/questarium.png"

cat > "$PAQ/usr/share/applications/questarium.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Questarium
Comment=Jeu de rôle solo
Exec=/opt/questarium/questarium
Icon=questarium
Categories=Game;RolePlaying;
StartupWMClass=com.questarium.app
DESKTOP

cat > "$PAQ/DEBIAN/control" <<CONTROL
Package: questarium
Version: ${VERSION}
Section: games
Priority: optional
Architecture: amd64
Depends: libgtk-3-0 | libgtk-3-0t64, pulseaudio-utils, libgomp1, libgstreamer1.0-0, libgstreamer-plugins-base1.0-0, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good
Recommends: gstreamer1.0-libav, libvulkan1, mesa-vulkan-drivers
Maintainer: Questarium
Description: Jeu de rôle solo
 Un monde à explorer, des donjons tirés au hasard, des combats au tour par tour
 et un groupe d'un à quatre personnages.
CONTROL

dpkg-deb --build --root-owner-group "$PAQ" >/dev/null
mv "$PAQ.deb" "$RACINE/build/"
echo "$RACINE/build/questarium_${VERSION}_amd64.deb"
