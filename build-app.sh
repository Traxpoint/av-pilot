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
(cd dist && zip -q "$(basename "${ZIP_FILE}")" "$(basename "${APP_FILE}")" \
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
