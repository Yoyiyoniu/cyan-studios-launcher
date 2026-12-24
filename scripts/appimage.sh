#!/usr/bin/env bash
# Genera el AppImage en dist/. Necesita cargo-packager.
set -euo pipefail
cd "$(dirname "$0")/.."

# Caché propia: así nuestro AppRun no afecta a otros proyectos que usen cargo-packager.
export XDG_CACHE_HOME="$PWD/target/appimage-cache"
tools="$XDG_CACHE_HOME/.cargo-packager/AppImage"
mkdir -p "$tools"

# El AppRun por defecto exporta LD_LIBRARY_PATH y PYTHONHOME, que heredarían Minecraft y el navegador.
# No hacen falta: linuxdeploy ya deja en el binario la ruta a sus bibliotecas.
cat > "$tools/AppRun-x86_64" <<'APPRUN'
#!/bin/sh
exec "$(dirname "$(readlink -f "$0")")/usr/bin/cyan-studios-launcher" "$@"
APPRUN
chmod 755 "$tools/AppRun-x86_64"

# El strip de linuxdeploy no entiende las bibliotecas de distribuciones recientes.
NO_STRIP=true cargo packager --release --formats appimage
