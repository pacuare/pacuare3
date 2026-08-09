import env from '#start/env'
import { defineConfig } from '@adonisjs/lucid'

const dbConfig = defineConfig({
  connection: 'postgres',
  connections: {
    // This app's own database: authorized users, cached Google profiles,
    // and space provisioning records.
    postgres: {
      client: 'pg',
      connection: env.get('DATABASE_URL'),
      migrations: {
        naturalSort: true,
        paths: ['database/migrations'],
      },
    },

    // Separate, read-only connection to the database holding the canonical
    // `pacuare_raw` table every user's space gets seeded from. This app
    // never migrates it -- see app/services/csv_export.ts.
    data: {
      client: 'pg',
      connection: env.get('DATA_DATABASE_URL'),
    },
  },
})

export default dbConfig
