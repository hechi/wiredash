# WireDash

WireDash is a self-hosted web UI for running private networks on top of [Headscale](https://github.com/juanfont/headscale), the open-source Tailscale control server. Admins create isolated networks, members add as many devices as they need, and every device connects with the normal Tailscale app.

![WireDash dashboard](reference/03-dashboard.png)

> [!WARNING]
> **Work in progress.** This project was written with the help of AI ([Kiro](https://kiro.dev)). I review the code as well as I can, but I am a single person and mistakes can slip through. I am not responsible for any damage, data loss or security issue. Use it at your own risk.

## Features

- **Isolated networks.** Devices in a network can reach each other and nothing else.
- **Two roles.** Admins manage networks, exit nodes, users and settings. Members create clients only in networks an admin assigned to them.
- **Full tunnel, admin only.** Off by default. An admin enables it per network through an approved exit node.
- **Advertised subnets.** A network can reach a real LAN (for example `192.168.10.0/24`) through a subnet router that an admin approves.
- **One-time join keys.** Creating a client gives a single-use, short-lived key and a ready-made `tailscale up` command.
- **Headscale config view.** Each network shows the ACL rules Headscale holds and whether they are in sync.
- **Accounts.** Invite-only sign-up, invite and password-reset links that expire, password change, audit log.

## Screenshots

<details>
<summary><b>All screens</b></summary>

**01 Login**

![01 Login](reference/01-login.png)

**02 Accept invite**

![02 Accept invite](reference/02-accept-invite.png)

**03 Dashboard**

![03 Dashboard](reference/03-dashboard.png)

**04 My clients**

![04 My clients](reference/04-my-clients.png)

**05 Networks**

![05 Networks](reference/05-networks.png)

**06 Network detail**

![06 Network detail](reference/06-network-detail.png)

**07 Exit nodes**

![07 Exit nodes](reference/07-exit-nodes.png)

**08 Users**

![08 Users](reference/08-users.png)

**09 Audit log**

![09 Audit log](reference/09-audit-log.png)

**10 Settings**

![10 Settings](reference/10-settings.png)

**11 New client (dialog)**

![11 New client (dialog)](reference/11-new-client.png)

**12 Client created (dialog)**

![12 Client created (dialog)](reference/12-client-created.png)

**13 New network (dialog)**

![13 New network (dialog)](reference/13-new-network.png)

**14 Add subnet (dialog)**

![14 Add subnet (dialog)](reference/14-add-subnet.png)

**15 Register exit node (dialog)**

![15 Register exit node (dialog)](reference/15-register-exit-node.png)

**16 Invite user (dialog)**

![16 Invite user (dialog)](reference/16-invite-user.png)

**17 User menu**

![17 User menu](reference/17-user-menu.png)

**18 Change password (dialog)**

![18 Change password (dialog)](reference/18-change-password.png)

**19 Password reset link (dialog)**

![19 Password reset link (dialog)](reference/19-password-reset-link.png)

**20 Client detail (dialog)**

![20 Client detail (dialog)](reference/20-client-detail.png)

**21 Set new password**

![21 Set new password](reference/21-set-new-password.png)

These images are generated from the running application with `e2e/run.sh`. See "Regenerating the screenshots" under Development.

</details>

## Quick start

You need Docker with Compose.

```sh
cp .env.example .env
# Edit .env: set WIREDASH_ADMIN_EMAIL, WIREDASH_ADMIN_PASSWORD (10+ characters)
# and HEADSCALE_PUBLIC_URL (the address your devices use to reach Headscale).
docker compose up --build
```

To run the published image instead of building it, use `docker-compose.prod.yml`. It pins WireDash to a released image by tag and digest:

```sh
docker compose -f docker-compose.prod.yml up -d
```

- WireDash: <http://localhost:4817>, sign in with the admin account from `.env`.
- Headscale: port 4818. This is the `--login-server` your devices use.

The first start creates the admin account and a Headscale API key. Both are kept in Docker volumes.

> [!NOTE]
> The default setup uses plain HTTP and suits local testing only. For real use, put WireDash and Headscale behind HTTPS, set `HEADSCALE_PUBLIC_URL` to the public address and set `SECURE_COOKIES=true`.

<details>
<summary><b>Configuration (.env)</b></summary>

| Variable | Default | Purpose |
|---|---|---|
| `PORT` | `4817` | Port of the WireDash UI and API. |
| `WIREDASH_ADMIN_EMAIL` | | First admin, created when the database has no users. |
| `WIREDASH_ADMIN_PASSWORD` | | Password of the first admin, at least 10 characters. |
| `HEADSCALE_PUBLIC_URL` | `http://localhost:4818` | Login server address that devices use. Must be reachable from them. |
| `HEADSCALE_PORT` | `4818` | Host port that Headscale is published on. |
| `HEADSCALE_BASE_DOMAIN` | `net.example.com` | MagicDNS base domain. |
| `SECURE_COOKIES` | `false` | Set to `true` when WireDash is served over HTTPS. |

Headscale's own configuration is in `deploy/headscale/config.yaml`.

</details>

## Architecture

```mermaid
flowchart LR
    Browser["Browser"] -->|"HTTP :4817"| WD
    subgraph WD["wiredash container"]
        API["Rust backend (axum)"] --- UI["Next.js static frontend"]
        API --- DB[("SQLite<br/>users, networks,<br/>clients, audit")]
    end
    API -->|"REST API + API key"| HS["headscale container<br/>:4818"]
    HS --- HSDB[("Headscale SQLite<br/>nodes, keys, policy")]
    Devices["Devices with the<br/>Tailscale app"] -->|"control plane"| HS
    Devices <-->|"WireGuard, direct or via DERP"| Devices
```

The Compose stack runs three services:

1. **`headscale`** is the official Headscale image. It hands out keys and addresses and enforces the ACL policy. Device traffic never passes through it.
2. **`headscale-bootstrap`** runs once at startup. It creates the API key that WireDash uses and stores it in a shared volume.
3. **`wiredash`** is one image with the Rust backend and the exported Next.js frontend. The backend serves the UI and a JSON API under `/api`. It stores its own data in SQLite and controls Headscale through Headscale's REST API.

<details>
<summary><b>How WireDash maps onto Headscale</b></summary>

| WireDash | Headscale |
|---|---|
| Network | An ACL tag `tag:<name>` plus a rule that lets the tag reach itself. |
| Client | A single-use, tagged pre-auth key. When the device joins it becomes a node with that tag. |
| Full tunnel | An extra ACL rule from the tag to `autogroup:internet`, plus an exit node whose routes an admin approved. |
| Advertised subnet | An ACL rule from the tag to the CIDR, plus a subnet router whose route an admin approved. |
| Rename client | Renames the node, so its MagicDNS name changes. |

WireDash owns the ACL policy. It rebuilds the whole policy from its database and pushes it to Headscale on every change. Do not edit the policy in Headscale by hand: the network page shows **OUT OF SYNC** when it differs, and **RE-SYNC** overwrites it.

Device addresses come from Headscale's single pool (`100.64.0.0/10`). Headscale cannot give each network its own subnet, so isolation comes from ACL tags, not from address ranges.

</details>

<details>
<summary><b>Security model</b></summary>

- Passwords are hashed with Argon2. Sessions are random tokens in an HTTP-only, SameSite=Lax cookie, stored as SHA-256 hashes.
- Every permission is checked on the server. Members get `403` on admin endpoints and `404` for networks and clients that are not theirs.
- Ten failed logins lock an email address for 15 minutes. The counter is stored in the database.
- Invite links expire after 7 days, and password-reset links after 24 hours. Both work once. A reset and a password change sign out the user's other sessions.
- Join keys are single-use and expire after 1 hour by default (adjustable in Settings).
- The Headscale API key is read from a file or an environment variable and never logged.
- The runtime image runs as a non-root user.

</details>

<details>
<summary><b>Project layout</b></summary>

```
.
├── backend/                 Rust service (axum, sqlx/SQLite)
│   ├── src/
│   │   ├── routes/          API handlers, one file per area
│   │   ├── headscale.rs     Headscale REST client
│   │   ├── policy.rs        ACL policy generation
│   │   ├── cidr.rs          Subnet validation
│   │   ├── auth.rs, db.rs   Sessions, passwords, schema, cleanup
│   │   └── main.rs, lib.rs
│   └── tests/api.rs         API tests against a mocked Headscale
├── frontend/                Next.js 14 (App Router, static export, Tailwind)
│   └── src/{app,components,lib}
├── e2e/                     Playwright run that captures the screenshots
├── reference/               Screenshots of the running app
├── deploy/headscale/        Headscale configuration
├── figcraft/wiredash/       UI design (Figcraft), the source of truth for the frontend
├── Dockerfile               Multi-stage build: frontend, backend, slim runtime
├── .github/workflows/       CI: tests, image build and publish
├── docker-compose.yml       Headscale + bootstrap + WireDash (built locally)
├── docker-compose.prod.yml  Same stack from the published image
└── AGENTS.md                Rules for AI agents working on this repo
```

</details>

## Development

Everything builds and runs in Docker, so you don't need Rust or Node installed locally.

<details>
<summary><b>Running the checks</b></summary>

```sh
# Backend: format, lint, unit and API tests
docker run --rm -v "$PWD/backend":/work -w /work \
  -v wd-rustup:/usr/local/rustup -v wd-cargo-registry:/usr/local/cargo/registry -v wd-cargo-target:/work/target \
  rust:1-bookworm sh -c 'cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test'

# Frontend: lint, typecheck, unit tests
docker run --rm -v "$PWD/frontend":/app -v wd-node-modules:/app/node_modules -w /app node:20-alpine \
  sh -c 'npm ci && npm run lint && npm run typecheck && npm test'

# Full image
docker build -t wiredash .
```

The named volumes cache the toolchain and dependencies between runs.

</details>

<details>
<summary><b>CI and published image (GitHub Actions)</b></summary>

`.github/workflows/ci.yml` runs the backend checks (fmt, clippy, tests) and the frontend checks (lint, typecheck, tests). It then builds the Docker image and smoke-tests it by starting the server and waiting for its health check.

- Push to `main`: the image is pushed to `ghcr.io/<owner>/<repo>` as `latest` and `sha-<short sha>`.
- Git tag `vX.Y.Z`: pushed as `X.Y.Z`, `X.Y` and `latest`.
- Pull requests: the image is built and tested, not pushed.

After the first push, set the package to public under the repository's **Packages** settings if you want others to pull it without logging in.

</details>

<details id="regenerating-the-screenshots">
<summary><b>Regenerating the screenshots</b></summary>

```sh
e2e/run.sh          # run and keep the stack running
e2e/run.sh --down   # run, then remove the stack and its volumes
```

The script builds the image, starts WireDash and Headscale in a separate Compose project (`wiredash-e2e`, ports 4817 and 4818), seeds users, networks and clients through the API, joins real Tailscale containers so devices show as online, then drives the UI with Playwright and writes `reference/NN-name.png`. The numbers match the screen numbers in `AGENTS.md`. Settings are in `e2e/e2e.env` (throwaway values only).

</details>

The UI design lives in `figcraft/wiredash/wiredash.figcraft`. Every screen has a number (01–21), listed in `AGENTS.md`. Changes to the UI start in the design, and the frontend has to match it.

## Limitations

- Desktop layout only.
- No traffic or throughput statistics, because Headscale doesn't record them.
- No email sending. Admins copy invite and reset links and pass them on.
- OIDC sign-in is planned but not built.
- Headscale does not officially support running in containers or behind reverse proxies.

## License

Copyright (C) 2026 Andreas Hechenberger. WireDash is free software under the [GNU Affero General Public License v3.0](LICENSE) (AGPL-3.0-only). If you run a modified version as a network service, you must offer its source code to the users of that service.

WireDash is an independent project. It is not affiliated with or endorsed by Headscale or Tailscale Inc. Headscale is BSD 3-Clause licensed and runs as a separate container from its official image. WireDash only talks to its REST API. "Tailscale" is a trademark of Tailscale Inc.
