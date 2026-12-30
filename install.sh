#!/usr/bin/env sh
# Animatra: install, update or uninstall with a single command.
#
#     curl -fsSL https://raw.githubusercontent.com/airylp/animatra/main/install.sh | sh
#
#   It asks what to do. The action can also be given (no questions):
#     … | sh -s -- install       (install or update)
#     … | sh -s -- build         (build the latest source on this machine)
#     … | sh -s -- uninstall
#
#   It downloads the latest version from GitHub Releases (seconds, no Rust needed).
#   If there is none for this machine (e.g. Linux ARM), it builds the source and
#   installs Rust with rustup if missing.
#   macOS: Animatra.app in /Applications (or ~/Applications without permission).
#   Linux: ~/.local/bin/animatra and an entry in the applications menu.
#   At the end it offers to connect an AI assistant.
#
# Optional variables: ANIMATRA_REPO (user/repo), ANIMATRA_VERSION (tag, e.g.
#   v0.1.0), ANIMATRA_REF (branch or tag to build; main), ANIMATRA_DESTINO
#   (installation folder, for tests), ANIMATRA_IDIOMA (es|en|fr).
set -eu

REPO="${ANIMATRA_REPO:-airylp/animatra}"
REF="${ANIMATRA_REF:-main}"
ACCION="${1:-}"
OS="$(uname)"

info() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }
# Mensajes en el idioma elegido: m "español" "english" "français".
m() { case "${IDIOMA:-es}" in en) printf '%s' "$2" ;; fr) printf '%s' "$3" ;; *) printf '%s' "$1" ;; esac; }

hay_terminal() { (: < /dev/tty) 2>/dev/null; }
leer() { # leer "pregunta" → respuesta en $r (de la terminal: el script llega por la tubería de curl)
    printf '%s' "$1" > /dev/tty
    read -r r < /dev/tty || r=""
}
pregunta() {
    if hay_terminal; then
        leer "$1 $(m '[s/N]' '[y/N]' '[o/N]') "
        case "$r" in s|S|si|sí|Sí|y|Y|yes|o|O|oui) return 0 ;; esac
    fi
    return 1
}

if [ "$OS" = "Darwin" ]; then
    APP_DIRS="${ANIMATRA_DESTINO:-/Applications $HOME/Applications}"
    CONFIG="$HOME/Library/Application Support/animatra"
    CACHE="$HOME/Library/Caches/animatra-compilacion"
    PLATAFORMA="macos-universal"
    EXT="zip"
elif [ "$OS" = "Linux" ]; then
    BIN_DIR="${ANIMATRA_DESTINO:-$HOME/.local/bin}"
    DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
    CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}/animatra"
    CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/animatra-compilacion"
    # Solo se publica para x86_64; en otras arquitecturas se compila.
    case "$(uname -m)" in
        x86_64 | amd64) PLATAFORMA="linux-x86_64" ;;
        *) PLATAFORMA="" ;;
    esac
    EXT="tar.gz"
else
    fail "$(m 'En Windows usa install.ps1 (PowerShell: irm https://raw.githubusercontent.com/airylp/animatra/main/install.ps1 | iex) o el instalador de https://github.com/airylp/animatra/releases' 'On Windows use install.ps1 (PowerShell: irm https://raw.githubusercontent.com/airylp/animatra/main/install.ps1 | iex) or the installer from https://github.com/airylp/animatra/releases' "Sous Windows, utilisez install.ps1 (PowerShell : irm https://raw.githubusercontent.com/airylp/animatra/main/install.ps1 | iex) ou l'installateur de https://github.com/airylp/animatra/releases")"
fi
MARCA="$CONFIG/version-instalada"
# Tamaños del ícono en el tema hicolor (Linux).
ICON_SIZES="16 32 64 128 256 512"

# ------------------------------------------------------------ idioma
# ANIMATRA_IDIOMA, el guardado en la sesión de la app o, si hay terminal y no
# se indicó acción, se pregunta (y se guarda para la app).
AJUSTES="$CONFIG/settings.json"
IDIOMA="${ANIMATRA_IDIOMA:-}"
GUARDAR_IDIOMA="$IDIOMA"
[ -n "$IDIOMA" ] || IDIOMA="$(sed -n 's/.*"lang": *"\(..\)".*/\1/p' "$AJUSTES" 2>/dev/null | head -n 1)"
if [ -z "$IDIOMA" ]; then
    case "${LC_ALL:-${LANG:-}}" in es*) IDIOMA=es ;; fr*) IDIOMA=fr ;; *) IDIOMA=en ;; esac
    if [ -z "$ACCION" ] && hay_terminal; then
        printf 'Language / Idioma / Langue\n  1) English\n  2) Español\n  3) Français\n' > /dev/tty
        case "$IDIOMA" in es) def=2 ;; fr) def=3 ;; *) def=1 ;; esac
        leer "[1-3] (Enter = $def): "
        case "${r:-$def}" in 2) IDIOMA=es ;; 3) IDIOMA=fr ;; *) IDIOMA=en ;; esac
        GUARDAR_IDIOMA="$IDIOMA"
    fi
fi
case "$IDIOMA" in es|en|fr) ;; *) IDIOMA=en ;; esac

# Leaves the language in the settings of the application.
guardar_idioma() {
    [ -n "$GUARDAR_IDIOMA" ] || return 0
    mkdir -p "$CONFIG"
    if grep -q '"lang"' "$AJUSTES" 2>/dev/null; then
        sed "s/\"lang\": *\"..\"/\"lang\": \"$GUARDAR_IDIOMA\"/" "$AJUSTES" > "$AJUSTES.tmp" && mv "$AJUSTES.tmp" "$AJUSTES"
    else
        printf '{ "lang": "%s" }\n' "$GUARDAR_IDIOMA" > "$AJUSTES"
    fi
}

# ------------------------------------------------------------ estado
instalado() {
    if [ "$OS" = "Darwin" ]; then
        for d in $APP_DIRS; do [ -d "$d/Animatra.app" ] && { echo "$d/Animatra.app"; return 0; }; done
        return 1
    fi
    [ -x "$BIN_DIR/animatra" ] && echo "$BIN_DIR/animatra"
}

# Tag de la versión a instalar: la pedida o la más reciente (incluye prototipos).
version_remota() {
    if [ -n "${ANIMATRA_VERSION:-}" ]; then echo "$ANIMATRA_VERSION"; return; fi
    curl -fsSL "https://api.github.com/repos/$REPO/releases?per_page=1" | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n 1
}

# ------------------------------------------------------------ desinstalar
desinstalar() {
    ruta="$(instalado || true)"
    if [ -z "$ruta" ]; then
        info "$(m 'animatra no está instalado.' 'animatra is not installed.' "animatra n'est pas installé.")"
    else
        if [ "$OS" = "Darwin" ]; then
            pkill -x animatra 2>/dev/null || true
            rm -rf "$ruta"
        else
            rm -f "$BIN_DIR/animatra" "$DATA/applications/animatra.desktop"
            for t in $ICON_SIZES; do rm -f "$DATA/icons/hicolor/${t}x${t}/apps/animatra.png"; done
            command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DATA/applications" 2>/dev/null || true
        fi
        rm -f "$MARCA"
        info "$(m "Desinstalado: $ruta" "Uninstalled: $ruta" "Désinstallé : $ruta")"
    fi
    # The character library and unsaved work are the user's: they are never deleted here.
    rm -f "$AJUSTES" "$CONFIG/link.json"
    if [ -d "$CONFIG/library" ] || [ -f "$CONFIG/autosave.animatra" ]; then
        info "$(m "Tu biblioteca de personajes sigue en $CONFIG" "Your character library is still in $CONFIG" "Votre bibliothèque de personnages reste dans $CONFIG")"
    else
        rmdir "$CONFIG" 2>/dev/null || true
    fi
}

# ------------------------------------------------------------ colocar
# Pone la app en su sitio (macOS) a partir de una Animatra.app ya armada.
colocar_app() {
    src="$1"
    destino=""
    for d in $APP_DIRS; do
        mkdir -p "$d" 2>/dev/null || true
        if [ -w "$d" ]; then destino="$d"; break; fi
    done
    [ -n "$destino" ] || fail "$(m "No hay permiso para escribir en: $APP_DIRS" "No permission to write to: $APP_DIRS" "Pas de permission d'écriture dans : $APP_DIRS")"
    abierta=0
    # ANIMATRA_NO_CERRAR (lo pone el actualizador de la app): no se cierra la app
    # abierta; la versión nueva se abre al pulsar «Reiniciar ahora».
    if [ -z "${ANIMATRA_NO_CERRAR:-}" ] && pgrep -x animatra >/dev/null 2>&1; then
        abierta=1
        osascript -e 'quit app "Animatra"' >/dev/null 2>&1 || pkill -x animatra || true
        sleep 1
    fi
    rm -rf "$destino/Animatra.app"
    mv "$src" "$destino/Animatra.app"
    # Fecha nueva: Finder, el Dock y Launchpad vuelven a leer el ícono (si no, a ratos muestran el de la caché o uno genérico).
    touch "$destino/Animatra.app" "$destino/Animatra.app/Contents/Info.plist" 2>/dev/null || true
    /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$destino/Animatra.app" 2>/dev/null || true
    ruta="$destino/Animatra.app"
    if [ "$abierta" = 1 ]; then open "$ruta" || true; fi
}

# Pone el ejecutable en su sitio (Linux) y crea la entrada del menú.
colocar_bin() {
    mkdir -p "$BIN_DIR"
    # Copia + rename: funciona aunque la app esté abierta.
    cp "$1" "$BIN_DIR/.animatra.nuevo"
    chmod +x "$BIN_DIR/.animatra.nuevo"
    mv "$BIN_DIR/.animatra.nuevo" "$BIN_DIR/animatra"
    ruta="$BIN_DIR/animatra"
    if [ -z "${ANIMATRA_DESTINO:-}" ]; then
        # Ícono generado por la propia app, escrito de forma atómica.
        ic="$(mktemp -d)"
        if "$ruta" --iconset "$ic" 2>/dev/null; then
            for t in $ICON_SIZES; do
                case $t in 64) f=icon_32x32@2x.png ;; *) f="icon_${t}x${t}.png" ;; esac
                d="$DATA/icons/hicolor/${t}x${t}/apps"
                mkdir -p "$d" && cp "$ic/$f" "$d/.animatra.png.nuevo" && mv -f "$d/.animatra.png.nuevo" "$d/animatra.png"
            done
            touch "$DATA/icons/hicolor" 2>/dev/null || true
        fi
        rm -rf "$ic"
        mkdir -p "$DATA/applications"
        cat > "$DATA/applications/animatra.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Animatra
Comment=$(m 'Cortometrajes animados con ayuda de una IA' 'Animated short films with an AI assistant' 'Courts métrages animés avec une IA')
Exec="$ruta" %f
Icon=animatra
Terminal=false
Categories=AudioVideo;Graphics;3DGraphics;
StartupWMClass=animatra
DESKTOP
        command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DATA/applications" 2>/dev/null || true
    fi
    case ":$PATH:" in *":$BIN_DIR:"*) ;; *) info "$(m "Añade $BIN_DIR a tu PATH para abrirlo con «animatra»." "Add $BIN_DIR to your PATH to run it as “animatra”." "Ajoutez $BIN_DIR à votre PATH pour le lancer avec «animatra».")" ;; esac
}

terminar() { # terminar versión
    mkdir -p "$CONFIG"
    echo "$1" > "$MARCA"
    guardar_idioma
    info "$(m "Instalado $1 en $ruta" "Installed $1 in $ruta" "$1 installé dans $ruta")"
    echo "RUTA_INSTALADA=$ruta"
    if [ "$OS" = "Darwin" ]; then programa="$ruta/Contents/MacOS/animatra"; else programa="$ruta"; fi
    revisar_ffmpeg
    bajar_voces
    conectar_ia
    info "$(m 'Listo: abre Animatra desde el menú de aplicaciones.' 'Done: open Animatra from the applications menu.' 'Terminé : ouvrez Animatra depuis le menu des applications.')"
}

# FFmpeg writes the videos. It is a separate program, installed with the system tools.
revisar_ffmpeg() {
    if command -v ffmpeg >/dev/null 2>&1; then return 0; fi
    orden=""
    if command -v brew >/dev/null 2>&1; then orden="brew install ffmpeg"
    elif command -v apt-get >/dev/null 2>&1; then orden="sudo apt-get install -y ffmpeg"
    elif command -v dnf >/dev/null 2>&1; then orden="sudo dnf install -y ffmpeg-free"
    elif command -v pacman >/dev/null 2>&1; then orden="sudo pacman -S --noconfirm ffmpeg"
    elif command -v zypper >/dev/null 2>&1; then orden="sudo zypper install -y ffmpeg"
    fi
    if [ -n "$orden" ] && pregunta "$(m "Falta FFmpeg, necesario para exportar videos. ¿Ejecutar «$orden»?" "FFmpeg is missing; it is needed to export videos. Run “$orden”?" "FFmpeg manque ; il est nécessaire pour exporter les vidéos. Exécuter «$orden» ?")"; then
        $orden < /dev/tty || info "$(m 'No se pudo instalar FFmpeg.' 'FFmpeg could not be installed.' "FFmpeg n'a pas pu être installé.")"
    else
        info "$(m "Para exportar videos instala FFmpeg${orden:+: $orden}" "To export videos, install FFmpeg${orden:+: $orden}" "Pour exporter des vidéos, installez FFmpeg${orden:+ : $orden}")"
    fi
}

# Generated voices, so that the characters speak. They can also be downloaded later.
bajar_voces() {
    if hay_terminal && [ -z "${ANIMATRA_DESTINO:-}" ] && pregunta "$(m '¿Descargar las voces de los personajes (135 MB)?' 'Download the voices of the characters (135 MB)?' 'Télécharger les voix des personnages (135 Mo) ?')"; then
        ANIMATRA_LANG="$IDIOMA" "$programa" voices || info "$(m 'No se pudieron descargar; puedes hacerlo desde la aplicación.' 'They could not be downloaded; you can do it from the application.' "Le téléchargement a échoué ; vous pouvez le refaire depuis l'application.")"
    fi
}

# Wizard that connects any AI assistant (also available in the application).
conectar_ia() {
    if hay_terminal && [ -z "${ANIMATRA_DESTINO:-}" ]; then
        ANIMATRA_LANG="$IDIOMA" "$programa" connect < /dev/tty > /dev/tty 2>&1 || true
    else
        info "$(m "Para conectar tu asistente de IA: $programa connect" "To connect your AI assistant: $programa connect" "Pour connecter votre assistant IA : $programa connect")"
    fi
}

# ------------------------------------------------------------ instalar (descarga)
instalar() {
    command -v curl >/dev/null 2>&1 || fail "$(m 'Hace falta curl.' 'curl is required.' 'curl est nécessaire.')"
    if [ -z "$PLATAFORMA" ]; then
        info "$(m "No hay versión publicada para $(uname -m): se compila en este equipo." "No published build for $(uname -m): building on this machine." "Pas de version publiée pour $(uname -m) : compilation sur cette machine.")"
        compilar
        return
    fi
    tag="$(version_remota || true)"
    if [ -z "$tag" ]; then
        if pregunta "$(m "No se encontró ninguna versión publicada. ¿Compilar en este equipo?" "No published version found. Build on this machine?" "Aucune version publiée. Compiler sur cette machine ?")"; then compilar; return; fi
        fail "$(m "No se encontró ninguna versión publicada en https://github.com/$REPO/releases" "No published version found at https://github.com/$REPO/releases" "Aucune version publiée sur https://github.com/$REPO/releases")"
    fi
    if [ "$(cat "$MARCA" 2>/dev/null || true)" = "$tag" ] && instalado >/dev/null && [ -z "$ACCION" ]; then
        info "$(m "Ya tienes la versión más reciente ($tag)." "You already have the latest version ($tag)." "Vous avez déjà la dernière version ($tag).")"
        return 0
    fi
    archivo="animatra-${tag#v}-$PLATAFORMA.$EXT"
    url="https://github.com/$REPO/releases/download/$tag/$archivo"
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    info "$(m "Descargando $archivo…" "Downloading $archivo…" "Téléchargement de $archivo…")"
    if ! curl -fL --progress-bar -o "$tmp/$archivo" "$url"; then
        if pregunta "$(m "No se pudo descargar $url. ¿Compilar en este equipo?" "Could not download $url. Build on this machine?" "Impossible de télécharger $url. Compiler sur cette machine ?")"; then compilar; return; fi
        fail "$(m "No se pudo descargar $url" "Could not download $url" "Impossible de télécharger $url")"
    fi
    if [ "$OS" = "Darwin" ]; then
        ditto -x -k "$tmp/$archivo" "$tmp/x"
        [ -d "$tmp/x/Animatra.app" ] || fail "$(m 'El archivo descargado no contiene Animatra.app' 'The download does not contain Animatra.app' "Le téléchargement ne contient pas Animatra.app")"
        # Sin firma de Apple: se quita la cuarentena para que abra sin avisos.
        xattr -dr com.apple.quarantine "$tmp/x/Animatra.app" 2>/dev/null || true
        colocar_app "$tmp/x/Animatra.app"
    else
        tar -xzf "$tmp/$archivo" -C "$tmp"
        colocar_bin "$tmp/animatra-${tag#v}-$PLATAFORMA/animatra"
    fi
    terminar "$tag"
}

# ------------------------------------------------------------ compilar
compilar() {
    command -v curl >/dev/null 2>&1 || fail "$(m 'Hace falta curl.' 'curl is required.' 'curl est nécessaire.')"
    command -v cc >/dev/null 2>&1 || {
        if [ "$OS" = "Darwin" ]; then
            fail "$(m 'Hace falta un compilador de C: ejecuta «xcode-select --install» y vuelve a intentarlo.' 'A C compiler is needed: run “xcode-select --install” and try again.' 'Un compilateur C est nécessaire : lancez «xcode-select --install» puis réessayez.')"
        else
            fail "$(m 'Hace falta un compilador de C (p. ej. «sudo apt install build-essential»).' 'A C compiler is needed (e.g. “sudo apt install build-essential”).' 'Un compilateur C est nécessaire (p. ex. «sudo apt install build-essential»).')"
        fi
    }
    # Rust: usa el instalado o lo instala con rustup en ~/.cargo (sin sudo).
    PATH="$HOME/.cargo/bin:$PATH"
    if ! command -v cargo >/dev/null 2>&1; then
        info "$(m 'Rust no encontrado; instalando con rustup en ~/.cargo' 'Rust not found; installing it with rustup in ~/.cargo' 'Rust introuvable ; installation avec rustup dans ~/.cargo')"
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --no-modify-path
    fi
    # rustup instalado pero sin toolchain por defecto: se elige la estable.
    if ! cargo --version >/dev/null 2>&1 && command -v rustup >/dev/null 2>&1; then
        rustup default stable || true
    fi
    cargo --version >/dev/null 2>&1 || fail "$(m 'Rust no funciona en este equipo (cargo --version falló).' 'Rust does not work on this machine (cargo --version failed).' 'Rust ne fonctionne pas sur cette machine (cargo --version a échoué).')"
    info "$(m 'Usando' 'Using' 'Utilisation de') $(cargo --version)"
    # Commit que se compila (para saber luego qué versión está instalada).
    sha="$(curl -fsSL "https://api.github.com/repos/$REPO/commits/$REF" 2>/dev/null | sed -n 's/^  "sha": *"\([0-9a-f]\{7\}\).*/\1/p' | head -n 1)"
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    info "$(m "Descargando el código ($REF)…" "Downloading the source ($REF)…" "Téléchargement du code ($REF)…")"
    curl -fsSL "https://codeload.github.com/$REPO/tar.gz/$REF" | tar -xz -C "$tmp" || fail "$(m "No se pudo descargar el código de $REPO ($REF)" "Could not download the source of $REPO ($REF)" "Impossible de télécharger le code de $REPO ($REF)")"
    src="$(find "$tmp" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
    info "$(m 'Compilando (la primera vez tarda unos minutos)…' 'Building (the first time takes a few minutes)…' 'Compilation (la première fois prend quelques minutes)…')"
    # La caché acelera las actualizaciones; si pasa de 3 GB se vacía.
    if [ -d "$CACHE" ] && [ "$(du -sk "$CACHE" | cut -f1)" -gt 3145728 ]; then
        rm -rf "$CACHE" && info "$(m 'Caché de compilación vaciada (pasaba de 3 GB)' 'Build cache emptied (it was over 3 GB)' 'Cache de compilation vidé (il dépassait 3 Go)')"
    fi
    # The page for the browser; without it the application still works.
    (cd "$src" && CARGO_TARGET_DIR="$CACHE" sh scripts/build-web.sh && mkdir -p target && cp -R "$CACHE/web-dist" target/) || info "$(m 'No se pudo incluir la versión para el navegador.' 'The browser version could not be included.' "La version pour le navigateur n'a pas pu être incluse.")"
    (cd "$src" && ANIMATRA_COMMIT="$sha" CARGO_TARGET_DIR="$CACHE" cargo build --release --locked -p animatra) || fail "$(m 'La compilación falló.' 'The build failed.' 'La compilation a échoué.')"
    version="$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$src/Cargo.toml" | head -n 1)"
    etiqueta="$REF${sha:+@$sha}"
    if [ "$OS" = "Darwin" ]; then
        app="$tmp/Animatra.app"
        mkdir -p "$app/Contents/MacOS"
        cp "$CACHE/release/animatra" "$app/Contents/MacOS/animatra"
        mkdir -p "$app/Contents/Resources"
        if "$app/Contents/MacOS/animatra" --iconset "$tmp/animatra.iconset" && iconutil -c icns "$tmp/animatra.iconset" -o "$app/Contents/Resources/animatra.icns"; then :; fi
        cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Animatra</string>
  <key>CFBundleDisplayName</key><string>Animatra</string>
  <key>CFBundleIdentifier</key><string>io.github.airylp.animatra</string>
  <key>CFBundleExecutable</key><string>animatra</string>
  <key>CFBundleIconFile</key><string>animatra</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
        codesign --force --deep -s - "$app" 2>/dev/null || true
        colocar_app "$app"
    else
        colocar_bin "$CACHE/release/animatra"
    fi
    terminar "$etiqueta"
}

# ------------------------------------------------------------ menú
case "$ACCION" in
    instalar | install | actualizar | update) instalar ;;
    compilar | build) compilar ;;
    desinstalar | uninstall) desinstalar ;;
    "")
        if ruta="$(instalado)"; then
            actual="$(cat "$MARCA" 2>/dev/null || echo '?')"
            if hay_terminal; then
                printf '%s\n  1) %s\n  2) %s\n  3) %s\n' "$(m "animatra $actual ya está instalado ($ruta)." "animatra $actual is already installed ($ruta)." "animatra $actual est déjà installé ($ruta).")" \
                    "$(m 'Actualizar' 'Update' 'Mettre à jour')" "$(m 'Desinstalar' 'Uninstall' 'Désinstaller')" "$(m 'Cancelar' 'Cancel' 'Annuler')" > /dev/tty
                leer "[1-3] (Enter = 1): "
                case "${r:-1}" in
                    1) instalar ;;
                    2) desinstalar ;;
                    *) info "$(m 'Nada que hacer.' 'Nothing to do.' 'Rien à faire.')" ;;
                esac
            else
                instalar
            fi
        elif hay_terminal; then
            if pregunta "$(m '¿Instalar animatra?' 'Install animatra?' 'Installer animatra ?')"; then instalar; else info "$(m 'Cancelado.' 'Cancelled.' 'Annulé.')"; fi
        else
            instalar
        fi
        ;;
    *) fail "$(m "Acción desconocida: $ACCION (usa instalar, compilar o desinstalar)" "Unknown action: $ACCION (use install, build or uninstall)" "Action inconnue : $ACCION (utilisez install, build ou uninstall)")" ;;
esac
