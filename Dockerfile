# ---------------------------------------------------------------------------
# AV Pilot – Multi-Stage-Build für den NETGEAR Align Controller (x86_64)
# ---------------------------------------------------------------------------
# Das Image ist immer linux/amd64 (Vorgabe für Align-Apps): beide Stufen sind
# auf linux/amd64 festgelegt, container.yml prüft die Architektur zusätzlich.

# Stage 1: Rust-Build – statisches Binary (musl), OpenSSL/libssh2/SQLite fest eingebaut
# Basis-Images per Digest festgelegt (reproduzierbar, nicht still austauschbar);
# Dependabot (docker) schlägt neue Digests als PR vor.
FROM --platform=linux/amd64 rust:1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS builder
RUN apt-get update \
 && apt-get install -y --no-install-recommends musl-tools \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-unknown-linux-musl
WORKDIR /app
# Optional für reproduzierbare Builds: --build-arg SOURCE_DATE_EPOCH=$(git log -1 --format=%ct)
ARG SOURCE_DATE_EPOCH
COPY Cargo.toml Cargo.lock build.rs LICENSE THIRD-PARTY-LICENSES.txt ./
COPY src ./src
COPY static ./static
COPY demo ./demo
# Player-Helfer für „Streams ansehen“ (per include_str! eingebettet, src/streams.rs)
COPY packaging/player-helper ./packaging/player-helper
ENV CC_x86_64_unknown_linux_musl=musl-gcc
RUN cargo build --release --locked --target x86_64-unknown-linux-musl --features vendored-openssl \
 && cp target/x86_64-unknown-linux-musl/release/av-pilot /av-pilot \
 # Datenverzeichnisse für den Laufzeit-Benutzer (UID/GID 10001 wie bisher,
 # damit vorhandene /data-Volumes weiter passen)
 && mkdir -p /rootfs/data /rootfs/archive /licenses \
 # Lizenztexte (GPL-3.0 und Fremdkomponenten) begleiten das Image
 && cp LICENSE THIRD-PARTY-LICENSES.txt /licenses/ \
 && chown -R 10001:10001 /rootfs/data /rootfs/archive

# Stage 2: Laufzeit-Image ohne Betriebssystem-Werkzeuge (keine Shell, kein apt,
# keine Bibliotheken): nur CA-Zertifikate, Zeitzonen, /etc/services und das Binary.
# Digest = linux/amd64-Variante von distroless/static-debian12:nonroot.
FROM --platform=linux/amd64 gcr.io/distroless/static-debian12:nonroot@sha256:52dcfbabb7457ea47c82f6e13af8c8a4a1d9f7b0145142b3ecab20f2b888411d
# build-app.sh setzt die Version aus Cargo.toml (--build-arg VERSION=…)
ARG VERSION=dev
LABEL org.opencontainers.image.title="AV Pilot" \
      org.opencontainers.image.description="AV-Geräte Verbindungsmanager und Überwachung für den NETGEAR Align Controller" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.source="https://github.com/Traxpoint/av-pilot" \
      org.opencontainers.image.licenses="GPL-3.0-or-later"
COPY --from=builder --chown=10001:10001 /rootfs/ /
COPY --from=builder /av-pilot /app/av-pilot
COPY --from=builder /licenses/ /licenses/
WORKDIR /app

ENV PORT=8080 \
    DATA_DIR=/data \
    RUST_LOG=info
# Optional: TLS_MODE=https|both|off, TLS_CERT/TLS_KEY (eigenes Zertifikat),
# AVPILOT_TOKEN=<geheim> (alt: SSHPILOT_TOKEN; Legacy: Startpasswort für admin, nur ohne Benutzer)

VOLUME ["/data"]
EXPOSE 8080
# Benutzer avpilot wie bisher (10001), nicht root
USER 10001:10001

# Healthcheck: `av-pilot healthcheck` fragt /health der eigenen Instanz ab und folgt
# denselben Einstellungen wie der Server (Admin-Menü > Umgebung: TLS_MODE, PORT,
# WEB_LISTEN_ADDRS; mit APP_ID ist TLS_MODE=off Standard). off/both → HTTP, sonst
# HTTPS (selbstsigniertes Zertifikat wird akzeptiert). /health = einfache
# Lebendprüfung; die ausführliche Prüfung liefert /healthz.
HEALTHCHECK --interval=30s --timeout=5s --start-period=60s \
  CMD ["/app/av-pilot", "healthcheck"]

# Die App läuft direkt als PID 1: sie beendet sich bei SIGTERM/SIGINT geordnet
# (health::shutdown) und startet keine Kindprozesse (Neustart nach einer
# Wiederherstellung per exec, gleiche PID) – tini wird nicht mehr gebraucht.
ENTRYPOINT ["/app/av-pilot"]
