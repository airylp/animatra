# Animatra for Windows: downloads the installer of the latest version and opens it.
#
#   [Net.ServicePointManager]::SecurityProtocol = 'Tls12'; irm https://raw.githubusercontent.com/airylp/animatra/main/install.ps1 | iex
#
# The installer is created by .github/workflows/release.yml in GitHub Releases.
# It also offers to install FFmpeg, which writes the videos. The AI connection
# wizard appears the first time that Animatra opens.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # Invoke-WebRequest va mucho más rápido sin barra
# Windows PowerShell 5.1 no activa TLS 1.2 por omisión (GitHub lo exige).
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$repo = if ($env:ANIMATRA_REPO) { $env:ANIMATRA_REPO } else { 'airylp/animatra' }
$lang = (Get-UICulture).TwoLetterISOLanguageName
function m($es, $en, $fr) { switch ($lang) { 'es' { $es } 'fr' { $fr } default { $en } } }

Write-Host (m '==> Buscando la última versión de animatra...' '==> Looking for the latest version of animatra...' '==> Recherche de la dernière version de animatra...')
# La más reciente aunque sea «pre-release» (releases/latest no las incluye).
$rels = Invoke-RestMethod -UseBasicParsing "https://api.github.com/repos/$repo/releases?per_page=1"
$rel = $rels[0]
if (-not $rel) { throw (m "$repo aún no tiene versiones publicadas." "$repo has no published versions yet." "$repo n'a pas encore de version publiée.") }
$asset = $rel.assets | Where-Object { $_.name -like '*setup*.exe' } | Select-Object -First 1
if (-not $asset) {
    throw (m "La versión $($rel.tag_name) no tiene instalador para Windows." "Version $($rel.tag_name) has no Windows installer." "La version $($rel.tag_name) n'a pas d'installateur Windows.")
}

if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) {
    if (Get-Command winget -ErrorAction SilentlyContinue) {
        $r = Read-Host (m 'Falta FFmpeg, necesario para exportar videos. Instalarlo con winget? [S/n]' 'FFmpeg is missing; it is needed to export videos. Install it with winget? [Y/n]' 'FFmpeg manque ; il est necessaire pour exporter les videos. L''installer avec winget ? [O/n]')
        if ($r -notmatch '^[nN]') { winget install --id Gyan.FFmpeg -e --accept-source-agreements --accept-package-agreements }
    } else {
        Write-Host (m '==> Para exportar videos instala FFmpeg: https://ffmpeg.org/download.html' '==> To export videos, install FFmpeg: https://ffmpeg.org/download.html' '==> Pour exporter des videos, installez FFmpeg : https://ffmpeg.org/download.html')
    }
}

$file = Join-Path $env:TEMP $asset.name
Write-Host (m "==> Descargando $($asset.name)..." "==> Downloading $($asset.name)..." "==> Téléchargement de $($asset.name)...")
Invoke-WebRequest -UseBasicParsing $asset.browser_download_url -OutFile $file

Write-Host (m '==> Abriendo el instalador...' '==> Opening the installer...' "==> Ouverture de l'installateur...")
try {
    $p = Start-Process -FilePath $file -PassThru -Wait
    if ($p.ExitCode -eq 0) {
        Write-Host (m "==> animatra $($rel.tag_name) instalado." "==> animatra $($rel.tag_name) installed." "==> animatra $($rel.tag_name) installé.")
    }
} finally {
    Remove-Item $file -ErrorAction SilentlyContinue
}
