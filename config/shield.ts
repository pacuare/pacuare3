import { defineConfig } from '@adonisjs/shield'

const shieldConfig = defineConfig({
  csp: {
    enabled: false,
    directives: {},
    reportOnly: false,
  },

  csrf: {
    enabled: true,
    exceptRoutes: [],
    enableXsrfCookie: false,
    methods: ['POST', 'PUT', 'PATCH', 'DELETE'],
  },

  // `/notebook/app/*` (the embedded marimo iframe) is proxied at the raw
  // Node HTTP server level -- see bin/server.ts -- and never reaches this
  // middleware, so there's no first-party page embedding itself in an
  // iframe for this guard to protect. Disabled rather than carved out with
  // an exception, since nothing in this app is meant to be embedded in
  // someone else's page either.
  xFrame: {
    enabled: false,
    action: 'DENY',
  },

  hsts: {
    enabled: true,
    maxAge: '180 days',
  },

  contentTypeSniffing: {
    enabled: true,
  },
})

export default shieldConfig
