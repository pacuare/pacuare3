import env from '#start/env'
import { defineConfig, drivers } from '@adonisjs/core/encryption'

// APP_KEY powers everything derived from it: signed cookies (including the
// session id cookie) and CSRF secrets. Generate with `openssl rand -hex 32`.
const encryptionConfig = defineConfig({
  default: 'app',
  list: {
    app: drivers.aes256gcm({
      id: 'app',
      keys: [env.get('APP_KEY')],
    }),
  },
})

export default encryptionConfig
