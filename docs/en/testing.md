# Automated tests

AV Pilot ships an automated test environment in `test/`. The detailed documentation is in German:
[docs/tests/README.md](../tests/README.md) (overview and how-to), [docs/tests/testkatalog.md](../tests/testkatalog.md)
(every test ID with purpose, steps and expected result) and [docs/tests/unit-tests.md](../tests/unit-tests.md)
(all Rust unit tests).

## Stages

| Stage | What | Against | Needs |
|---|---|---|---|
| `unit` | Rust unit tests (158) | the code | Rust, libssh2-1-dev, pkg-config, libssl-dev |
| `api` | integration/API tests (70 IDs) | the running app over HTTP/WebSocket | built app, Node.js ≥ 22 |
| `proto` | SSH, SFTP, forwarding, Telnet, VNC, RDP, SNMP v1/v2c/v3, traps, mail, webhook, syslog, SIEM, TFTP, active-active, OIDC (42 IDs + 2 Rust interop tests) | real servers in Docker containers (`test/targets/`, network `172.31.250.0/24`) and local sinks | Docker with Compose |
| `sim` | AV detection: lighting, codecs/control systems, own standards, LAN+WLAN (20 IDs) | simulators in Linux network namespaces | root |
| `ui` | web UI in Chromium (13 IDs) | running app + Playwright | `cd test && npm ci && npx playwright install --with-deps chromium` |
| `docs` | checks that every test is documented in the catalogue and vice versa | code ↔ docs | Node.js |

## Running

```bash
cargo build --locked
test/run.sh                    # everything this machine can run; missing prerequisites = skipped
test/run.sh unit api docs      # quick, no Docker, no root
sudo -E test/run.sh all        # all stages, strict: missing prerequisites = failure
node --test --test-name-pattern "API-AUTH-05" test/integration/   # a single test
```

Each test file starts its own app instance with an empty data directory under `/tmp`, a free port and
`TLS_MODE=off`, so tests never touch a real installation. Results: `test-results/<stage>.xml` (JUnit) and
`test-results/zusammenfassung.txt`. CI: `.github/workflows/tests.yml` runs all stages on GitHub Actions.

## Adding a test

Pick the stage, give the test the next free ID (e.g. `API-DEV-17`) at the start of its name, add a row to
the catalogue, and for a new Rust unit test add its description to `test/tools/unit-beschreibungen.json`
and run `node test/tools/catalog.mjs --write-unit`. `test/run.sh docs` must report the catalogue as complete.

## Not automated

Real AV/lighting/control hardware, the NETGEAR Align controller, LDAP/AD, the built-in SFTP server,
Windows RDP with NLA, load and 24/7 operation, visual layout, real mail/webhook/SIEM services and the
`.app` build. See [the German overview](../tests/README.md#was-nicht-automatisiert-ist) for how to check them.
