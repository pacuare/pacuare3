/*
|--------------------------------------------------------------------------
| Test runner entry point
|--------------------------------------------------------------------------
|
| The "test.ts" file is the entry point for running Japa tests, via
| `node ace test`. See tests/bootstrap.ts for suite/plugin configuration.
|
*/

import 'reflect-metadata'
import { Ignitor } from '@adonisjs/core'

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
  })
  .testRunner()
  .configure(() => {})
  .run(async (app) => {
    let { configure, processCLIArgs, run } = await import('@japa/runner')
    let { configureSuite, plugins, runnerHooks } = await import('../tests/bootstrap.ts')

    processCLIArgs(process.argv.splice(2))
    configure({
      ...app.rcFile.tests,
      forceExit: true,
      plugins,
      setup: runnerHooks.setup,
      teardown: runnerHooks.teardown,
      configureSuite,
    })

    await run()
  })
