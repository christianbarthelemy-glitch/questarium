#!/bin/sh
# Inscrit dans l'application iPad les droits de ios/Runner/Runner.entitlements, avec une
# signature sans compte. À lancer sur un Mac : outils/droits-ipad.sh chemin/Runner.app
set -eu
app="$1"
droits="$(dirname "$0")/../ios/Runner/Runner.entitlements"
for f in "$app"/Frameworks/*; do
  [ -e "$f" ] && codesign --force --sign - "$f"
done
codesign --force --sign - --entitlements "$droits" --generate-entitlement-der "$app"
codesign -d --entitlements - --xml "$app" | grep -q increased-memory-limit
