# AGENTS.md

Guidance for AI agents working in this repository.

## Project overview

Wiredash is a web admin UI for managing private networks on top of [Headscale](https://github.com/juanfont/headscale) (self-hosted Tailscale control server). Clients use the normal Tailscale apps. The Rust backend talks to the Headscale REST API (`/api/v1`, bearer API key). The Next.js frontend is served by the same image. Wiredash and Headscale run together through `docker-compose.yml`.

### Product decisions

- Roles: `admin` and `member`. Admins manage networks, exit nodes, users, settings, and every client. Members create any number of clients, but only in networks an admin assigned to them.
- A network is an isolated group: one Headscale ACL tag (`tag:<name>`) and one ACL rule. Every peer in a network can reach every other peer in it, and nothing else.
- Full tunnel is off by default. Only an admin can enable it per network. It is implemented as an approved exit node that the network is allowed to use. Members can never enable it.
- Creating a client creates a single-use, short-lived, tagged Headscale pre-auth key. The UI shows the `tailscale up --login-server ... --authkey ...` command once.
- A network can have advertised subnets (private IPv4 CIDRs, admin only, no overlap between networks). Each one adds an ACL rule from the network's tag to that CIDR. A client created with "Advertise subnet" becomes the subnet router, and an admin approves its route. Nothing is reachable before approval.
- The network page shows the rules Headscale actually holds for the network and whether they match what Wiredash expects (in sync, out of sync, unknown). An admin can re-push the policy.
- Wiredash generates the full Headscale ACL policy from its own database and pushes it. It owns the policy. Do not edit the policy by hand.
- Wiredash's own state (users, roles, assignments, audit log) lives in SQLite. Headscale keeps its own database.
- Login is email and password. Registration is invite-only. Keep the auth layer ready for OIDC, but do not build it yet.
- Desktop layout only for now.
- Headscale does not officially support running behind reverse proxies or in containers. Run it from the official image, keep the setup minimal, and document anything non-standard.

| Part | Stack | Directory |
|------|-------|-----------|
| Backend | Rust (Cargo), SQLite | `backend/` |
| Frontend | Next.js (TypeScript, App Router) | `frontend/` |
| VPN control plane | Headscale | `docker-compose.yml` |
| Design | Figcraft (MCP) | `figcraft/wiredash/wiredash.figcraft` |
| Packaging | Docker (multi-stage) | `Dockerfile`, `docker-compose.yml` |

## Repository layout

```
.
├── AGENTS.md
├── Dockerfile              # single image: backend binary + built frontend
├── docker-compose.yml
├── backend/                # Rust crate / workspace
├── frontend/               # Next.js app
└── figcraft/
    └── wiredash/           # project folder for the design
        └── wiredash.figcraft     # the current design, the only one
```

## Design is the source of truth

The Figcraft design decides how the frontend looks. When code and design disagree, the code is wrong.

- Use the Figcraft MCP tools for every design task. Do not work from memory, screenshots pasted elsewhere, or guesses.
- Keep exactly one Figcraft file for the current design: `figcraft/wiredash/wiredash.figcraft`. Figcraft can only save under `/Users/poxy/FigCraft/`, so save there, then copy the file into `figcraft/wiredash/`. Edit that file. Do not create copies, versions, or alternates (no `final`, `v2`, `old`). Git history holds the older versions.
- Read the design before building or changing any UI: `inspect_document`, `get_node`, `design_context`, and `screenshot` for the visual.
- Take values from the design: colors, spacing, type, radii, sizes, layout, states. Map design variables and styles to CSS variables or Tailwind theme tokens in one place. Do not hard-code values that exist in the design.
- Map design components to React components one to one. Name them alike.
- If the design is missing something you need (a state, a breakpoint, an empty or error view), add it to the Figcraft file first, then implement it. Do not invent UI in code.
- If a design change is requested, change the Figcraft file first, then the code.

### Screen numbers

Every screen in the Figcraft file has a number in its name. Use the number when you talk about a screen, and keep the numbering when you add screens (append, do not renumber). Layout: one row per group, 1540 px column pitch, nothing overlapping.

| # | Screen | # | Screen |
|---|--------|---|--------|
| 01 | Login | 09 | Audit log |
| 02 | Accept invite | 10 | Settings |
| 03 | Dashboard | 11 | New client (dialog) |
| 04 | My clients | 12 | Client created (dialog) |
| 05 | Networks | 13 | New network (dialog) |
| 06 | Network detail | 14 | Add subnet (dialog) |
| 07 | Exit nodes | 15 | Register exit node (dialog) |
| 08 | Users | 16 | Invite user (dialog) |
| 18 | Change password (dialog) | 17 | User menu (open) |
| 19 | Password reset link (dialog) | 20 | Client detail (dialog) |
| 21 | Set new password |  |  |

### Design approval (required before building the frontend)

Do not write frontend code until the user has approved the design.

1. Create or update the design in the Figcraft file.
2. Show the user the result: `screenshot` of each page, state, and breakpoint, plus a short list of what the design contains.
3. Stop and ask for approval. Silence is not approval.
4. Build the frontend only after the user approves. If the user requests changes, update the design, show it again, and wait again.
5. If you change the design after approval, get approval again for that change before building it.

### Design-to-code comparison (required before done)

Before reporting any frontend work as done:

1. Run the app from the Docker image (see Verification).
2. Take a screenshot of each affected page or state in the running app.
3. Take the matching screenshot from Figcraft (`screenshot`). Use `compare_design` where it applies.
4. Compare at each designed breakpoint. Check layout, spacing, typography, colors, icons, and states (hover, focus, disabled, empty, error, loading).
5. Fix every difference in the code. Repeat until they match.
6. In the final report, state what you compared and the result. List any difference you could not resolve.

## Docker

Everything is bundled into one Docker image. Nothing is considered working until it works inside that image.

- `Dockerfile` is multi-stage:
  1. Frontend stage: install dependencies and run `next build`.
  2. Backend stage: `cargo build --release`, with dependency layers cached.
  3. Runtime stage: a slim base with the backend binary and the built frontend assets, running as a non-root user.
- The Wiredash image holds the Rust backend and the built frontend. The backend serves the API and the frontend assets. Headscale runs as a separate service in `docker-compose.yml` (official image). Both services also need a verification pass.
- Expose a health endpoint (`/healthz`) and a Docker `HEALTHCHECK`.
- Configure through environment variables. Never bake secrets into the image. Keep `.env` out of git and maintain `.env.example`.
- Keep `.dockerignore` current (`target/`, `node_modules/`, `.next/`, `.git/`).
- Pin base image versions.

Port: the app listens on **4817** inside and outside the container. Do not use 3000 (the user already runs other services there). Set it through a `PORT` environment variable with 4817 as the default, including `next dev`/`next start` and the Docker `EXPOSE` line.

Commands:

```sh
docker build -t wiredash .
docker run --rm -p 4817:4817 --env-file .env wiredash
# or
docker compose up --build
```

## Verification (required before saying "done")

Run these checks. Report the actual results. Do not claim success on code that was not run.

1. Backend, in `backend/`:
   ```sh
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
2. Frontend, in `frontend/`:
   ```sh
   npm run lint
   npm run typecheck
   npm test
   ```
3. Image: `docker build -t wiredash .` must succeed from a clean checkout.
4. Runtime: start the container, then confirm:
   - `curl -f http://localhost:4817/healthz` succeeds.
   - The affected API endpoints respond correctly.
   - The affected pages load in the container, with no console or server errors.
5. Design match: complete the design-to-code comparison above.
6. Add or update tests for every behavior you change. A bug fix includes a test that fails without the fix.

### Running the checks without local toolchains

Rust and a current Node may not be installed on the host. Run the checks in containers (the named volumes cache the toolchain and dependencies):

```sh
# Backend
docker run --rm -v "$PWD/backend":/work -w /work \
  -v wd-rustup:/usr/local/rustup -v wd-cargo-registry:/usr/local/cargo/registry -v wd-cargo-target:/work/target \
  rust:1-bookworm sh -c 'cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test'

# Frontend
docker run --rm -v "$PWD/frontend":/app -v wd-node-modules:/app/node_modules -w /app node:20-alpine \
  sh -c 'npm ci && npm run lint && npm run typecheck && npm test'
```

Compose needs a `.env` (copy `.env.example`). The Wiredash UI is on port 4817 and Headscale on 4818.

If a check fails, fix it. If you cannot run a check, say which one and why. Do not report the task as finished.

## Backend conventions (Rust)

- Stable toolchain, pinned in `rust-toolchain.toml`. Edition 2021 or later.
- Return `Result` and propagate errors with `?`. Use `thiserror` for library errors and `anyhow` only at the binary edge. No `unwrap()` or `expect()` in non-test code unless the invariant is documented.
- Validate all input at the API boundary. Use parameterized queries only.
- Keep the Headscale API key in an environment variable and never log it. Use `tracing` for logs. Never log secrets or personal data.
- Keep handlers thin. Put logic in modules that are testable without HTTP.
- Add `#[cfg(test)]` unit tests next to the code, and integration tests in `backend/tests/`.
- Avoid `unsafe`. If you must use it, comment why it is sound.
- Commit `Cargo.lock`.

## Frontend conventions (Next.js)

- TypeScript with `strict` on. No `any` without a comment.
- App Router. Use server components by default and add `"use client"` only when needed.
- Call the backend through one typed API client module. Do not scatter `fetch` calls.
- Styling uses design tokens taken from Figcraft. See "Design is the source of truth".
- Meet accessibility basics: semantic HTML, labels, focus states, keyboard use, and contrast.
- Commit the lockfile and use `npm ci` in Docker.
- Use `output: "standalone"` or a static export so the runtime image stays small.

## General rules

- Make the smallest change that solves the task. No unrequested refactors or features.
- Follow the existing style. Run the formatters before committing.
- Never commit secrets, `.env`, `target/`, `node_modules/`, or `.next/`.
- Do not run destructive commands (force push, `reset --hard`, `rm -rf` outside build output) without asking.
- Ask when requirements are unclear, rather than guessing.
- Use small commits with clear messages.

## Definition of done

- [ ] Backend checks pass (fmt, clippy, tests).
- [ ] Frontend checks pass (lint, typecheck, tests).
- [ ] The Docker image builds from scratch.
- [ ] The container runs, and the health check and affected flows work.
- [ ] The user approved the design before the frontend was built.
- [ ] The frontend matches the Figcraft design, verified with screenshots at each breakpoint.
- [ ] `figcraft/wiredash/` still holds exactly one design file, and it is current.
- [ ] Tests cover the change.
- [ ] The final report lists what was run and what was compared.
