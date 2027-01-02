#!/usr/bin/env bash
# Réunit Godot, le pont et le paysage dans un cadre que l'application ouvre elle-même :
#   cadre-ipad.sh ipad|simulateur <dossier où le poser>
# Seules les trois fonctions du pont en sortent : rien ne se mélange avec l'application.
set -euo pipefail
SORTE="$1"; VERS="$2"
RACINE="$(cd "$(dirname "$0")/../.." && pwd)"
LIB="$RACINE/build/moteur3d/$SORTE/libgodot.a"
C="$VERS/QuestariumPaysage.framework"
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
CADRES="AVFAudio AVFoundation AudioToolbox CFNetwork CoreAudio CoreFoundation CoreGraphics CoreHaptics CoreImage CoreMIDI CoreMedia CoreMotion CoreText CoreVideo FileProvider Foundation GameController IOSurface ImageIO Metal OpenGLES QuartzCore Security UIKit UserNotifications"
if [ "$SORTE" = ipad ]; then SDK=iphoneos; CIBLE=arm64-apple-ios17.0; CADRES="$CADRES MetalFX"; else SDK=iphonesimulator; CIBLE="$(uname -m)-apple-ios17.0-simulator"; fi
rm -rf "$C"; mkdir -p "$C"
printf '_paysage_montrer\n_paysage_cacher\n_paysage_visible\n' > "$TMP/sorties.txt"
# L'écran d'accueil en SwiftUI de Godot ne sert qu'à une application qui ne fait que cela.
cp "$LIB" "$TMP/libgodot.a"; LIB="$TMP/libgodot.a"
APPLI="$(ar -t "$LIB" | grep -E '^app\.ios\..*\.o$' || true)"
[ -z "$APPLI" ] || { ar -d "$LIB" $APPLI; ranlib "$LIB"; }
LIENS=(); for f in $CADRES; do LIENS+=(-framework "$f"); done
xcrun -sdk "$SDK" clang++ -target "$CIBLE" -std=c++17 -fobjc-arc -O2 -c "$RACINE/outils/moteur3d/pont.mm" -o "$TMP/pont.o"
xcrun -sdk "$SDK" clang++ -dynamiclib -target "$CIBLE" "$TMP/pont.o" -Wl,-all_load "$LIB" "${LIENS[@]}" -lz -lc++ \
  -Wl,-exported_symbols_list,"$TMP/sorties.txt" -Wl,-dead_strip -install_name @rpath/QuestariumPaysage.framework/QuestariumPaysage -o "$C/QuestariumPaysage"
strip -x "$C/QuestariumPaysage"
"$RACINE/outils/moteur3d/emballer.sh" "$C/pays.zip" $([ "$SORTE" = ipad ] || echo opengl)
cp "$RACINE/build/moteur3d/$SORTE/"LICENCE* "$C/"
P="$C/Info.plist"
/usr/libexec/PlistBuddy -c "Add :CFBundleExecutable string QuestariumPaysage" -c "Add :CFBundleIdentifier string fr.questarium.paysage" \
  -c "Add :CFBundleName string QuestariumPaysage" -c "Add :CFBundlePackageType string FMWK" -c "Add :CFBundleShortVersionString string 1.0" \
  -c "Add :CFBundleVersion string 1" -c "Add :MinimumOSVersion string 17.0" -c "Add :CFBundleSupportedPlatforms array" \
  -c "Add :CFBundleSupportedPlatforms:0 string $([ "$SORTE" = ipad ] && echo iPhoneOS || echo iPhoneSimulator)" "$P" >/dev/null
nm -gU "$C/QuestariumPaysage"
codesign --force --sign - "$C"
du -sh "$C"
