# Pacuare3 Agent Guide

This is the v3 Pacuare Reserve app: Google-authenticated management of
per-user marimo notebook "spaces" -- a Docker container + volume per user,
provisioned by talking directly to the host Docker daemon (no third-party
sandboxing service). Built on [AdonisJS](https://adonisjs.com) v7, rendered
server-side with [Edge](https://edgejs.dev) -- there's essentially no
client-side logic, so there's no frontend framework/bundler, just plain CSS
and one small static script. Use these conventions when continuing to build
it out.

## Commands

```sh
npm i
npm run db:migrate
npm run dev
npm run build
npm run start:prod
npm test
npm run lint
npm run typecheck
```

`npm test` runs `node ace test`, which runs the [Japa](https://japa.dev)
suites declared in `adonisrc.ts`'s `tests.suites`: `tests/unit/**/*.spec.ts`
always runs, needing no infrastructure; `tests/functional/**/*.spec.ts`
(auth revocation, space provisioning, full HTTP-level route gating via a
real listening server started by `tests/bootstrap.ts`) skips itself
test-by-test when `DATABASE_URL`/`DATA_DATABASE_URL` aren't set -- see
README.md's Testing section. `tests/helpers.ts` has the shared
`authCookieHeader()`/`uniqueEmail()`/`hasTestDatabase` helpers.
`bin/test.ts` boots the app once for the whole run with `forceExit: true`,
so unlike the old `node --test` setup there's no per-file teardown to
remember -- Japa only imports spec files after the app has booted, so none
of them can hit the premature-service-import problem below either.

## Layout

- `app/controllers/` owns the HTTP actions, one file per resource
  (`home_controller.ts`, `settings_controller.ts`, `notebook_controller.ts`,
  `admin_controller.ts`, `auth_controller.ts`, `auth/google_controller.ts`)
- `start/routes.ts` defines the route table
- `start/kernel.ts` wires up global + named middleware
- `app/middleware/auth_middleware.ts` loads (and re-verifies) the current
  user every request; `require_auth_middleware.ts` / `require_admin_middleware.ts`
  are the named middleware routes opt into
- `app/models/` are the Lucid models (`authorized_user.ts`, `user.ts`,
  `space.ts`); `database/migrations/` holds their schema
- `app/services/docker/` is the Docker Engine API client and per-user space
  provisioning logic
- `app/services/data_source.ts` is the read-only "data" database connection
  holding canonical `pacuare_raw` (a separate Lucid connection, see
  `config/database.ts`)
- `app/services/notebook_proxy.ts` + `bin/server.ts` proxy
  `/notebook/app/*` (the embedded marimo iframe) at the raw Node HTTP
  server level, entirely outside AdonisJS's router/middleware -- see the
  doc comment at the top of `notebook_proxy.ts` before touching this
- `app/validators/` holds VineJS schemas for form input (admin actions)
- `resources/views/` holds Edge templates: top-level pages
  (`home.edge`, `settings.edge`), reusable `components/` (document shell,
  app shell, page shell, avatar), and `partials/`
- `public/css/app.css` is the only stylesheet; `public/js/register-sw.js`
  is the only client-side script in the app
- `notebook/` is the space container image (Dockerfile, entrypoint,
  bootstrap script, default notebook) -- plain Python/Docker, untouched by
  the framework choice

## Authorization Model

`authorized_users` (email, role) is the single source of truth for who can
sign in and whether they're an admin. `users` is just a cache of Google
profile data for people who have signed in. `verifySessionAuth()` (in
`app/middleware/auth_middleware.ts`) re-checks `authorized_users` on every
request, so revoking access takes effect immediately -- don't duplicate
role onto `users`.

## Route Ownership

- Start from `start/routes.ts` and map each route to the narrowest owning
  controller.
- Keep controllers thin -- push anything more than orchestration into
  `app/services/`.
- Move shared UI into `resources/views/components/` or `partials/`, not
  ad-hoc duplication across pages.

## Build-Out Notes

- Prefer putting code in the narrowest owner before introducing shared
  modules. Avoid generic dumping-ground directories.
- Session data is file-backed (`config/session.ts`, `tmp/sessions/`)
  rather than the Edge-cookie default store -- `notebook_proxy.ts` depends
  on being able to read a session's data straight off disk, outside of
  AdonisJS's own request pipeline. Don't switch session stores without
  updating that.
- CSRF tokens are shared into every Edge template automatically by
  `@adonisjs/shield` once a template accesses `ctx.view` -- use
  `{{ csrfField() }}` (double braces; it returns Edge's "safe" wrapper, not
  triple braces) inside forms rather than threading a token through props.
- The root `ace.js` registers [`@poppinss/ts-exec`](https://npmjs.com/package/@poppinss/ts-exec)'s
  loader before handing off to `bin/console.ts`, so `node ace <command>`
  (and `npm run dev`/`npm run db:migrate`, which shell out to it) run
  straight from TypeScript source -- no build step, decorators and
  `#`-subpath imports both just work. It's the same loader
  `@adonisjs/assembler` spawns `node ace serve`/`node ace test`'s child
  processes with, and it enforces strict Node.js module resolution (explicit
  extensions, no directory imports), so nothing works here that wouldn't
  also work in production. `node ace build` rewrites `ace.js` for production
  to import the already-compiled `bin/console.js` instead (see
  `@adonisjs/assembler`'s `Bundler#createAceFile`), so ts-exec never ships.
- AdonisJS services (`@adonisjs/core/services/*`, `@adonisjs/lucid/services/db`,
  etc.) assume the app has already booted by the time they're imported.
  Never import one at the top of `bin/server.ts` or `bin/console.ts`
  directly -- import it lazily (e.g. inside an `app.booted()` hook, like
  `app/services/notebook_proxy.ts` is loaded in `bin/server.ts`) instead.
