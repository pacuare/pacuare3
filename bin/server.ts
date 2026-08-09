/*
|--------------------------------------------------------------------------
| HTTP server entry point
|--------------------------------------------------------------------------
|
| The "server.ts" file is the entry point for starting the AdonisJS HTTP
| server. See bin/create_notebook_aware_server.ts for why it wraps
| AdonisJS's own request handler in a plain Node `http.Server`.
|
*/

import 'reflect-metadata'
import { Ignitor, prettyPrintError } from '@adonisjs/core'

import { createNotebookAwareServer } from './create_notebook_aware_server.ts'

// Imported lazily (after the app boots, via `app.booted()` below) rather
// than statically up top: `#services/notebook_proxy` pulls in
// `@adonisjs/core/services/encryption`, which -- like every AdonisJS
// service -- assumes it's only ever imported after the container is ready.
// A static import here would run at module-evaluation time, before Ignitor
// has even constructed the `Application`.
let notebookProxy: typeof import('#services/notebook_proxy')

const APP_ROOT = new URL('../', import.meta.url)

const IMPORTER = (filePath: string) => {
  if (filePath.startsWith('./') || filePath.startsWith('../')) {
    return import(new URL(filePath, APP_ROOT).href)
  }
  return import(filePath)
}

new Ignitor(APP_ROOT, { importer: IMPORTER })
  .tap((app) => {
    app.booting(async () => {
      await import('#start/env')
    })
    app.booted(async () => {
      notebookProxy = await import('#services/notebook_proxy')
    })
    app.listen('SIGTERM', () => app.terminate())
    app.listenIf(app.managedByPm2, 'SIGINT', () => app.terminate())
  })
  .httpServer()
  .start((handler) => createNotebookAwareServer(handler, notebookProxy))
  .catch((error) => {
    process.exitCode = 1
    prettyPrintError(error)
  })
