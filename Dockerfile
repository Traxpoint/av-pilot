# ---------------------------------------------------------------------------
# AV Pilot – Multi-Stage-Build für den NETGEAR Align Controller (x86_64)
# ---------------------------------------------------------------------------

# Stage 1: Rust-Build
FROM rust:1-bookworm AS builder
RUN apt-get update \
 && apt-get install -y --no-install-recommends pkg-config libssh2-1-dev libssl-dev \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY static ./static
RUN cargo build --release --locked

# Stage 2: Schlankes Laufzeit-Image
FROM debian:bookworm-slim
ARG VERSION=1.30.0
LABEL org.opencontainers.image.title="AV Pilot" \
      org.opencontainers.image.description="SSH-, Telnet-, RDP- & VNC-Client und Verbindungsmanager für AV-Geräte (NETGEAR Align Controller)" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.source="https://github.com/Traxpoint/ssh-web-pilot" \
      org.opencontainers.image.licenses="GPL-3.0-or-later"
RUN apt-get update \
 && apt-get install -y --no-install-recommends libssh2-1 ca-certificates curl \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd -r sshpilot && useradd -r -g sshpilot -u 10001 sshpilot \
 && mkdir -p /data && chown sshpilot:sshpilot /data
WORKDIR /app
COPY --from=builder /app/target/release/sshpilot-web /app/sshpilot-web

ENV PORT=8080 \
    DATA_DIR=/data \
    RUST_LOG=info
# Optional: TLS_MODE=https|both|off, TLS_CERT/TLS_KEY (eigenes Zertifikat),
# SSHPILOT_TOKEN=<geheim> (Legacy: Startpasswort für admin, nur ohne Benutzer)

VOLUME ["/data"]
EXPOSE 8080
USER sshpilot

# Healthcheck folgt TLS_MODE (wie main.rs): off/both → HTTP auf PORT,
# sonst (https, Standard) → HTTPS auf PORT; -k wegen selbstsigniertem Zertifikat.
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s \
  CMD case "$(echo "${TLS_MODE:-https}" | tr 'A-Z' 'a-z')" in \
        off|both) url="http://127.0.0.1:${PORT:-8080}/" ;; \
        *)        url="https://127.0.0.1:${PORT:-8080}/" ;; \
      esac; \
      curl -fsSk -o /dev/null "$url" || exit 1

ENTRYPOINT ["/app/sshpilot-web"]
