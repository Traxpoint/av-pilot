#!/usr/bin/env bash
# ---------------------------------------------------------------------------
# Erzeugt das Docker-Image und paketiert es als .app-Datei.
#
# Die .app-Datei ist ein gzip-komprimierter Docker-Image-Tarball
# (Ausgabe von `docker save`). Sie kann auf dem NETGEAR Align Controller
# über die App-Verwaltung hochgeladen werden – oder auf jedem beliebigen
# Docker-Host mit `docker load -i <datei>.app` geladen werden.
# ---------------------------------------------------------------------------
set -euo pipefail
cd "$(dirname "$0")"

IMAGE="sshpilot-web"
VERSION=$(grep '^version' Cargo.toml | head -1 | cut -d'"' -f2)
APP_FILE="dist/${IMAGE}-${VERSION}.app"
ZIP_FILE="dist/${IMAGE}-${VERSION}-app.zip"

echo "==> Baue Docker-Image ${IMAGE}:${VERSION} (linux/amd64) ..."
docker build --platform linux/amd64 --build-arg VERSION="${VERSION}" -t "${IMAGE}:${VERSION}" -t "${IMAGE}:latest" .

echo "==> Paketiere ${APP_FILE} ..."
mkdir -p dist
docker save "${IMAGE}:${VERSION}" "${IMAGE}:latest" | gzip -9 > "${APP_FILE}"

# Release-Assets: ZIP und SHA256SUMS (beide mit `gh release create` hochladen).
echo "==> Erzeuge ${ZIP_FILE} und dist/SHA256SUMS ..."
rm -f "${ZIP_FILE}"
(cd dist && zip -q "$(basename "${ZIP_FILE}")" "$(basename "${APP_FILE}")" \
  && sha256sum "$(basename "${ZIP_FILE}")" > SHA256SUMS)

SIZE=$(du -h "${APP_FILE}" | cut -f1)
echo ""
echo "Fertig: ${APP_FILE} (${SIZE})"
echo "Release-Assets: ${ZIP_FILE}, dist/SHA256SUMS"
echo ""
echo "Auf dem Align Controller: App-Verwaltung öffnen → .app-Datei hochladen."
echo "Manuell auf einem Docker-Host:"
echo "  docker load -i ${APP_FILE}"
echo "  docker run -d --name sshpilot -p 8080:8080 -v sshpilot-data:/data ${IMAGE}:${VERSION}"
