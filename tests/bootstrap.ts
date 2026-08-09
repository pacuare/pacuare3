import { assert } from '@japa/assert'
import { apiClient } from '@japa/api-client'
import testUtils from '@adonisjs/core/services/test_utils'
import type { Config } from '@japa/runner/types'

import { createNotebookAwareServer } from '../bin/create_notebook_aware_server.ts'
import * as notebookProxy from '../app/services/notebook_proxy.ts'

/**
 * `bin/test.ts` only dynamically imports this file from inside
 * `.run(async (app) => { ... })` -- i.e. after the app has booted and
 * started -- so, unlike most of this codebase's other entry points, it's
 * safe for these to be plain top-of-file imports.
 */

const PORT = Number(process.env.PORT ?? 3333)

export const plugins: Config['plugins'] = [
  assert(),
  apiClient({ baseURL: `http://localhost:${PORT}` }),
]

export const runnerHooks: Required<Pick<Config, 'setup' | 'teardown'>> = {
  setup: [],
  teardown: [],
}

/**
 * The "functional" suite gets a real, listening HTTP server for the
 * whole suite -- the exact same notebook-proxy-aware wrapper
 * bin/server.ts uses (see that file, and app/services/notebook_proxy.ts,
 * for why `/notebook/app/*` needs one) -- rather than AdonisJS's server
 * on its own. Resolving the setup hook to a close function (what
 * `testUtils.httpServer().start()` returns) makes Japa run it as the
 * matching teardown automatically.
 */
export const configureSuite: Config['configureSuite'] = (suite) => {
  if (suite.name === 'functional') {
    suite.setup(() =>
      testUtils.httpServer().start((handler) => createNotebookAwareServer(handler, notebookProxy)),
    )
  }
}
