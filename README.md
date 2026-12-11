# Pacuare3

The v3 Pacuare Reserve web app. Its job is to manage per-user
[marimo](https://marimo.io) notebook sandboxes: each authorized user gets
their own **space** -- a Docker container running marimo, backed by its own
volume -- seeded with a copy of the reserve's `pacuare_raw` data, that they
can use to explore it. "Space" is deliberately generic: it's the unit
sharing will be built on top of later.

This app talks directly to the host's Docker daemon (via its Unix socket) to
create and manage spaces -- there's no third-party sandboxing service in the
loop.

This is the Laravel for Rust port of the original AdonisJS app: same
behavior, same schema, same templates translated to Inertia + React pages
styled by the original stylesheet.

## What it does

- **Google sign-in.** Users authenticate with Google OAuth2 (via Laravel's
  built-in social login). Only emails on the app authorized list
  (`app_authorized_users` table) can sign in. For local development only,
  when no Google credentials are configured, a dev sign-in acts as
  `PACUARE_DEV_EMAIL` (see `.env.example`); it never enables in production.
- **App access.** Who may use the app at all lives in
  `app_authorized_users`: `user` gets the dashboard, `admin` also gets
  the admin dashboard on the admin subdomain. That list is managed only
  from the admin dashboard -- there is no other way to add app users.
  Access is re-verified on every request, so revocation takes effect
  immediately.
- **Space sharing (scaffold).** The `authorized_users` list managed from
  `/settings` (`member`/`admin`) is reserved for future per-space
  sharing. It grants no app access by itself.
- **Notebook spaces.** Signed-in users can provision a space from `/`.
  Provisioning creates a container + volume, copies the `pacuare_raw` table
  from the app database into the space's own local SQLite database,
  and starts a marimo notebook host on it. From settings, users can:
  - **Update** -- re-pull the latest notebook image and recreate the
    container from it, picking up a newer marimo/system without touching
    the volume (notebook code and database are untouched).
  - **Reset** -- re-seed the space with a fresh copy of `pacuare_raw`
    (leaves notebook code alone).
  - **Delete** -- remove the container and volume entirely.

## One database, two audiences

- `DATABASE_URL` -- the app database: `app_authorized_users`, the
  space-sharing scaffold (`authorized_users`), cached Google profiles
  (`users`), space provisioning records (`spaces`), and the canonical
  `pacuare_raw` reserve data. Provisioning copies `pacuare_raw` from here
  into each new space.

`pacuare_raw` is managed through the **admin dashboard** on the admin
subdomain (`PACUARE_ADMIN_HOST`, default `admin.pacuare.dev` -- routed by
host, wildcard DNS on Laravel Cloud). Only signed-in app admins (the
`admin` role in `app_authorized_users`) can reach it; everyone else gets
a 404. The console provides app-user management (add app users, change
roles, remove access -- the only way app access is granted), a table
browser (every table, paginated rows), a raw SQL command line, and SQL
import (paste or `.sql` upload, run in one transaction). Locally both databases are the
same SQLite file; in production point `DATABASE_URL` at Postgres
(`database-postgres` feature, already enabled).

## Two images, on purpose

- The root `Dockerfile` builds this app itself.
- `notebook/Dockerfile` builds the image every space's container runs: a
  fixed marimo + pandas install plus an entrypoint that seeds a space's
  volume on first boot (and re-seeds it when told to). This is the image
  "Update" re-pulls. Unchanged from the original app -- plain Python/Docker.

## Shape

Built on [Laravel for Rust](https://laravel.com/rust/docs) with Inertia +
React + TypeScript pages (`resources/js/pages/`), styled by a direct port
of the original `public/css/app.css`. The Paper design ("Pacuare3") defines
the dark-teal app shell: `#16323C` ground, 41px sidebar, 14px-radius white
content card.

- `src/routes/web.rs` defines the route table.
- `src/http/handlers/` owns the HTTP actions: `home.rs`, `settings.rs`,
  `notebook.rs` (provision/reset/update/destroy), `admin.rs`, `auth.rs`
  (logout + dev sign-in), `google.rs` (Google OAuth2), `data_admin.rs`
  (the subdomain console), and `notebook_proxy.rs` (the
  `/notebook/app/*` proxy).
- `src/http/middleware/verify_authorized.rs` holds `ensure_authorized` /
  `ensure_admin`; `HandleInertiaRequests` re-verifies the signed-in user
  against `authorized_users` on every request and shares it as a prop.
- `src/models/` holds the models (`authorized_user.rs`, `user.rs`,
  `space.rs`); `database/migrations/` holds their schema. The seed
  migration grants the first admin account (`aleks@rutins.com`).
- `src/services/` holds the Docker Engine API client + space provisioning
  logic (`src/services/docker/`), the `pacuare_raw` export
  (`data_source.rs`), the data-admin SQL operations (`data_admin.rs`), and
  the notebook proxy helpers (`notebook_proxy.rs`).
- `public/` holds the PWA assets (logo, icons, manifest, service worker)
  carried over from the original app.

`/notebook/app/*` (the embedded marimo iframe) is proxied to the user's
space container with a Bearer token injected server-side, outside CSRF
protection, so marimo's own request/response bodies (kernel API and
WebSocket upgrades) reach it byte-for-byte untouched. Our own cookies are
never forwarded upstream -- the space runs the user's own notebook code.

One deliberate deviation from the original topology: provisioning also
publishes the space's notebook port on loopback (`127.0.0.1`, ephemeral)
and prefers that address, so the app can reach marimo when it is not itself
attached to the `pacuare-spaces` network (the usual local setup). When the
app does share the network, the bridge address is the fallback.

## Setup

```sh
cp .env.example .env   # then fill in APP_KEY, GOOGLE_CLIENT_ID, etc.
laravel migrate:fresh  # or: cargo run -- migrate:fresh
```

The app needs access to a Docker daemon to provision spaces -- either run
it on a machine with Docker, or bind-mount the host's
`/var/run/docker.sock`. Build the notebook image locally before
provisioning a space for the first time:

```sh
docker build -t pacuare3-notebook:latest ./notebook
```

Seed a small sample `pacuare_raw` dataset for local development (the
seeder only inserts when the table is empty; production data is managed
through the data-admin console):

```sh
laravel db:seed        # or: cargo run -- db:seed
```

Then run the app:

```sh
laravel dev            # server + queue worker + Vite
# or, without the CLI / Herd:
npm run build && cargo run
```

With no Google credentials configured and `APP_ENV=local`, the signed-out
page offers a dev sign-in as `PACUARE_DEV_EMAIL` so the app is usable
before Google is set up. Set `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET`
(with redirect URI `${APP_URL}/auth/google/callback`) and real Google
sign-in takes over automatically.

## Commands

```sh
cargo test                    # feature + service tests
cargo clippy --all-targets
cargo fmt
npm run types:check           # frontend typecheck
npm run check                 # frontend lint/format
npm run build                 # production frontend assets
laravel migrate:fresh         # (re)create the app database schema
```

## Testing

`cargo test` runs the suites in `tests/`, mirroring the original app's
coverage: CSV encoding, space naming, the tar builder, the Docker Engine
API client against a fake Unix-socket daemon, the notebook proxy's path
and WebSocket-frame helpers, space provisioning against a fake Docker
client, authorization revocation, admin management, and full HTTP-level
route gating (`tests/notebook_spaces.rs`). Tests use isolated rolled-back
databases and need no Docker daemon or Google credentials.
