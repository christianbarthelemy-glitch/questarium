#!/usr/bin/env bash
# Range le projet du paysage dans un seul fichier que Godot ouvre tel quel.
#   emballer.sh <fichier.zip> [opengl]   opengl : pour l'iPad simulé, qui n'a pas ce que Godot demande à Metal
set -euo pipefail
RACINE="$(cd "$(dirname "$0")/../.." && pwd)"
case "$1" in /*) VERS="$1" ;; *) VERS="$PWD/$1" ;; esac
mkdir -p "$(dirname "$VERS")"
python3 -I - "$RACINE/monde3d" "$VERS" "${2:-}" <<'P'
import os, sys, zipfile
source, vers, rendu = sys.argv[1:]
with zipfile.ZipFile(vers, 'w', zipfile.ZIP_DEFLATED) as z:
    for d, sous, fichiers in os.walk(source):
        sous[:] = sorted(s for s in sous if not s.startswith('.'))
        for f in sorted(fichiers):
            if not f.startswith('.') and not f.endswith(('.import', '.uid')):
                p = os.path.join(d, f)
                i = zipfile.ZipInfo(os.path.relpath(p, source), (2027, 1, 1, 0, 0, 0))
                i.compress_type = zipfile.ZIP_DEFLATED
                i.external_attr = 0o644 << 16
                contenu = open(p, 'rb').read()
                if f == 'project.godot' and rendu == 'opengl':
                    avant = contenu
                    contenu = contenu.replace(b'rendering_method="mobile"', b'rendering_method="gl_compatibility"').replace(b'rendering_method.mobile="mobile"', b'rendering_method.mobile="gl_compatibility"')
                    assert contenu != avant
                z.writestr(i, contenu)
P
