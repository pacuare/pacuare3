import env from '#start/env'
import { defineConfig } from '@adonisjs/core/http'

export const http = defineConfig({
  generateRequestId: false,
  allowMethodSpoofing: false,
  cookie: {
    domain: '',
    path: '/',
    maxAge: '30 days',
    httpOnly: true,
    secure: env.get('NODE_ENV') === 'production',
    sameSite: 'lax',
  },
})
