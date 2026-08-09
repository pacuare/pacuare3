/*
|--------------------------------------------------------------------------
| Environment variables service
|--------------------------------------------------------------------------
|
| The `Env.create` method creates an instance of the Env service. The
| service validates the environment variables and also cast values
| to JavaScript data types.
|
*/

import { Env } from '@adonisjs/core/env'

export default await Env.create(new URL('../', import.meta.url), {
  NODE_ENV: Env.schema.enum(['development', 'production', 'test'] as const),
  PORT: Env.schema.number.optional(),
  HOST: Env.schema.string.optional({ format: 'host' }),

  // Secret AdonisJS derives cookie signing / session-file / CSRF keys from.
  // Generate with `openssl rand -hex 32`.
  APP_KEY: Env.schema.string(),

  // Public origin this app is served from -- used to build the Google OAuth
  // callback URL.
  APP_URL: Env.schema.string({ format: 'url', tld: false }),

  // App database: authorized users, Google identities, and per-user space
  // provisioning records.
  DATABASE_URL: Env.schema.string(),

  // Separate database holding the canonical `pacuare_raw` table. This app
  // only reads from it, to seed new spaces.
  DATA_DATABASE_URL: Env.schema.string(),

  // Google OAuth2 client, from https://console.cloud.google.com/apis/credentials
  // Authorized redirect URI: ${APP_URL}/auth/google/callback
  GOOGLE_CLIENT_ID: Env.schema.string(),
  GOOGLE_CLIENT_SECRET: Env.schema.string(),

  // Docker daemon this app provisions per-user spaces against.
  DOCKER_SOCKET_PATH: Env.schema.string.optional(),
  DOCKER_API_VERSION: Env.schema.string.optional(),

  // Bridge network every space's container is attached to, so the app can
  // reach marimo on each container's address.
  DOCKER_NETWORK: Env.schema.string.optional(),

  // Image every space's container runs, built from ./notebook.
  NOTEBOOK_IMAGE: Env.schema.string.optional(),

  // Only needed if NOTEBOOK_IMAGE lives in a private registry.
  DOCKER_REGISTRY_USERNAME: Env.schema.string.optional(),
  DOCKER_REGISTRY_PASSWORD: Env.schema.string.optional(),
  DOCKER_REGISTRY_SERVER: Env.schema.string.optional(),
})
