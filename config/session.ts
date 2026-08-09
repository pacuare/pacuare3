import env from '#start/env'
import { defineConfig, stores } from '@adonisjs/session'

// Shared with app/services/notebook_proxy.ts, which reads session data
// straight off disk outside of AdonisJS's own request pipeline (see that
// file for why).
export const SESSION_COOKIE_NAME = 'pacuare_session'
export const SESSION_AGE = '30 days'

const sessionConfig = defineConfig({
  enabled: true,
  cookieName: SESSION_COOKIE_NAME,

  // Keep the user signed in across browser restarts, matching the original
  // app's 30-day session cookie.
  clearWithBrowser: false,
  age: SESSION_AGE,

  cookie: {
    path: '/',
    httpOnly: true,
    secure: env.get('NODE_ENV') === 'production',
    sameSite: 'lax',
  },

  // File-backed (rather than the default in-cookie store) so the cookie
  // only ever carries an opaque session id -- app/services/notebook_proxy.ts
  // depends on being able to read a session's data straight from disk.
  // Relative to the app root (matches app/services/notebook_proxy.ts, which
  // resolves the same path via `app.tmpPath()`).
  store: 'file',
  stores: {
    file: stores.file({ location: './tmp/sessions' }),
  },
})

export default sessionConfig
