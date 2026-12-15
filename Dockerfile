# ---------------------------------------------------------------------------
# AV Pilot – Multi-Stage-Build für den NETGEAR Align Controller (x86_64)
# ---------------------------------------------------------------------------

# Stage 1: Rust-Build
# Basis-Images per Digest festgelegt (reproduzierbar, nicht still austauschbar);
# Dependabot (docker) schlägt neue Digests als PR vor.
FROM rust:1-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85 AS builder
RUN apt-get update \
 && apt-get install -y --no-install-recommends pkg-config libssh2-1-dev libssl-dev \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /app
# Optional für reproduzierbare Builds: --build-arg SOURCE_DATE_EPOCH=$(git log -1 --format=%ct)
ARG SOURCE_DATE_EPOCH
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY static ./static
COPY demo ./demo
RUN cargo build --release --locked

# Stage 2: Schlankes Laufzeit-Image
FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
# build-app.sh setzt die Version aus Cargo.toml (--build-arg VERSION=…)
ARG VERSION=dev
LABEL org.opencontainers.image.title="AV Pilot" \
      org.opencontainers.image.description="AV-Geräte Verbindungsmanager und Überwachung für den NETGEAR Align Controller" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.source="https://github.com/Traxpoint/av-pilot" \
      org.opencontainers.image.licenses="GPL-3.0-or-later"
RUN apt-get update \
 && apt-get install -y --no-install-recommends libssh2-1 ca-certificates curl tini \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd -r avpilot && useradd -r -g avpilot -u 10001 avpilot \
 && mkdir -p /data /archive && chown avpilot:avpilot /data /archive
WORKDIR /app
COPY --from=builder /app/target/release/av-pilot /app/av-pilot

ENV PORT=8080 \
    DATA_DIR=/data \
    RUST_LOG=info
# Optional: TLS_MODE=https|both|off, TLS_CERT/TLS_KEY (eigenes Zertifikat),
# AVPILOT_TOKEN=<geheim> (alt: SSHPILOT_TOKEN; Legacy: Startpasswort für admin, nur ohne Benutzer)

VOLUME ["/data"]
EXPOSE 8080
USER avpilot

# Healthcheck folgt TLS_MODE (wie main.rs): off/both → HTTP auf PORT,
# sonst (https, Standard) → HTTPS auf PORT; -k wegen selbstsigniertem Zertifikat.
# Mit APP_ID ist der Standard TLS_MODE=off (siehe appcfg::platform_default).
# /health = einfache Lebendprüfung; die ausführliche Prüfung (Geräteabfrage,
# Trap-Empfänger, Datenbanken, Speicherplatz, Uhr) liefert /healthz.
HEALTHCHECK --interval=30s --timeout=5s --start-period=60s \
  CMD if [ -n "${APP_ID:-}" ]; then def=off; else def=https; fi; \
      case "$(echo "${TLS_MODE:-$def}" | tr 'A-Z' 'a-z')" in \
        off|both) url="http://127.0.0.1:${PORT:-8080}/health" ;; \
        *)        url="https://127.0.0.1:${PORT:-8080}/health" ;; \
      esac; \
      curl -fsSk -o /dev/null "$url" || exit 1

# tini als PID 1: reicht SIGTERM an die App weiter (geordnetes Beenden bei
# docker stop/Update) und räumt Zombie-Prozesse ab
ENTRYPOINT ["/usr/bin/tini", "--", "/app/av-pilot"]
