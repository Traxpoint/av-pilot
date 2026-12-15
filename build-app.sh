#!/usr/bin/env bash
# ---------------------------------------------------------------------------
# Erzeugt das Docker-Image und paketiert es als .app-Datei.
#
# Die .app-Datei ist ein gzip-komprimierter Docker-Image-Tarball
# (Ausgabe von `docker save`) für beliebige Docker-Hosts ohne Registry-Zugang:
# `docker load -i <datei>.app`.
#
# Der NETGEAR Align Controller nimmt diese Datei NICHT an: Er installiert nur
# Pakete, die NETGEARs Align AppHub aus dem Registry-Image erzeugt. Das Image
# dafür (ghcr.io/traxpoint/av-pilot:<version> mit sha256-Digest) veröffentlicht
# der Workflow .github/workflows/container.yml bei jedem Release.
# ---------------------------------------------------------------------------
set -euo pipefail
cd "$(dirname "$0")"

IMAGE="av-pilot"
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
# Hinweis in die ZIP: nicht für den Align Controller (nur über den Align AppHub)
cat > dist/HINWEIS-ALIGN-CONTROLLER.txt <<'TXT'
AV Pilot – Hinweis zum NETGEAR Align Controller / Note on the NETGEAR Align Controller

DE: Diese .app-Datei lässt sich NICHT auf dem NETGEAR Align Controller installieren.
    Apps für den Align Controller gibt es ausschließlich über den NETGEAR Align AppHub;
    AV Pilot ist dort noch nicht verfügbar. Die .app ist ein Docker-Image für andere
    Docker-Hosts:  docker load -i av-pilot-<version>.app

EN: This .app file CANNOT be installed on the NETGEAR Align Controller.
    Apps for the Align Controller are available only through the NETGEAR Align AppHub;
    AV Pilot is not available there yet. The .app is a Docker image for other
    Docker hosts:  docker load -i av-pilot-<version>.app

https://github.com/Traxpoint/av-pilot
TXT
(cd dist && zip -q "$(basename "${ZIP_FILE}")" "$(basename "${APP_FILE}")" HINWEIS-ALIGN-CONTROLLER.txt \
  && sha256sum "$(basename "${ZIP_FILE}")" > SHA256SUMS)

SIZE=$(du -h "${APP_FILE}" | cut -f1)
echo ""
echo "Fertig: ${APP_FILE} (${SIZE})"
echo "Release-Assets: ${ZIP_FILE}, dist/SHA256SUMS"
echo ""
echo "Hinweis: Der Align Controller nimmt die .app nicht an (nur Pakete aus dem Align AppHub)."
echo "Auf einem Docker-Host:"
echo "  docker load -i ${APP_FILE}"
echo "  docker run -d --name av-pilot -p 8080:8080 -v avpilot-data:/data ${IMAGE}:${VERSION}"
