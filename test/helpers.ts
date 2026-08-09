import { randomUUID } from 'node:crypto'
import { mkdir, writeFile } from 'node:fs/promises'
import { join } from 'node:path'

import { Ignitor } from '@adonisjs/core'
import { MessageBuilder } from '@adonisjs/core/helpers'
import { CookieClient } from '@adonisjs/core/http'
// Not imported statically: every AdonisJS service (`@adonisjs/core/services/*`,
// `@adonisjs/lucid/services/db`, and anything -- like our own models -- that
// pulls one in transitively) assumes the app has already booted by the time
// it's imported. This module is imported at the top of every test file,
// before `bootApp()` has run, so those imports have to stay dynamic and
// happen only inside functions that already awaited `bootApp()`.

import { SESSION_COOKIE_NAME } from '../config/session.ts'
import { createNotebookAwareServer } from '../bin/create_notebook_aware_server.ts'

/**
 * True when real Postgres connection strings were provided (as opposed to
 * the dummy values in the repo's own `.env`). DB-backed integration tests
 * are skipped when this is false, so `npm test` still passes with zero
 * infrastructure; CI provisions Postgres and sets these before running the
 * suite.
 */
export const hasTestDatabase = Boolean(process.env.DATABASE_URL)
export const hasTestDataDatabase = Boolean(process.env.DATA_DATABASE_URL)

let counter = 0

/** A unique-per-call email so DB-backed tests never collide with each other. */
export function uniqueEmail(label: string): string {
  counter += 1
  return `${label}-${Date.now()}-${counter}@example.test`
}

const APP_ROOT = new URL('../', import.meta.url)

const IMPORTER = (filePath: string) => {
  if (filePath.startsWith('./') || filePath.startsWith('../')) {
    return import(new URL(filePath, APP_ROOT).href)
  }
  return import(filePath)
}

let bootPromise: Promise<void> | undefined
let bootedApp: import('@adonisjs/core/types').ApplicationService | undefined

/**
 * Boots the real AdonisJS app (all providers registered and booted, same as
 * production) without starting an HTTP server -- enough for Lucid models
 * and services like `#services/notebook_proxy` to work. `node:test` runs
 * each test *file* in its own process, so this is safe to call from every
 * file that needs it; within one file/process it only boots once.
 *
 * Every test file that calls this (directly or via `startTestServer`/
 * `authCookieHeader`) must also register a top-level
 * `after(() => stopApp())`, or the process hangs after tests finish --
 * Lucid keeps its Postgres connection pools open until the app is
 * explicitly terminated.
 */
export function bootApp(): Promise<void> {
  bootPromise ??= new Ignitor(APP_ROOT, { importer: IMPORTER })
    .tap((app) => {
      app.booting(async () => {
        await import('#start/env')
      })
    })
    .testRunner()
    .run(async (app) => {
      bootedApp = app
    })
  return bootPromise
}

/** Terminates the app booted by `bootApp()` -- closes Lucid's Postgres connection pools, etc. A no-op if `bootApp()` was never called. */
export async function stopApp(): Promise<void> {
  if (!bootPromise) return
  await bootPromise
  await bootedApp?.terminate()
}

export interface TestServer {
  baseUrl: string
  fetch(path: string, init?: RequestInit): Promise<Response>
  close(): Promise<void>
}

/**
 * Boots the app (if needed) and starts a real, listening HTTP server --
 * the exact same notebook-proxy-aware wrapper bin/server.ts uses -- on an
 * ephemeral port, for HTTP-level integration tests.
 */
export async function startTestServer(): Promise<TestServer> {
  await bootApp()

  let { default: appService } = await import('@adonisjs/core/services/app')
  let notebookProxy = await import('#services/notebook_proxy')
  let server = await appService.container.make('server')
  await server.boot()

  let httpServer = createNotebookAwareServer(server.handle.bind(server), notebookProxy)
  await new Promise<void>((resolve) => httpServer.listen(0, '127.0.0.1', resolve))

  let address = httpServer.address()
  if (!address || typeof address === 'string') throw new Error('expected the server to have a port')
  let baseUrl = `http://127.0.0.1:${address.port}`

  return {
    baseUrl,
    fetch: (path, init) => fetch(new URL(path, baseUrl), init),
    close: async () => {
      await new Promise<void>((resolve) => httpServer.close(() => resolve()))
      await stopApp()
    },
  }
}

/** Builds a `Cookie` header that authenticates as the given user id, by writing a session file directly (matching config/session.ts's file store) and signing its id the way `@adonisjs/session` signs the session cookie. */
export async function authCookieHeader(userId: number): Promise<string> {
  await bootApp()

  let sessionId = randomUUID()
  await mkdir('./tmp/sessions', { recursive: true })
  let message = new MessageBuilder().build({ auth: { userId } }, undefined, sessionId)
  await writeFile(join('./tmp/sessions', `${sessionId}.txt`), message, 'utf-8')

  let { default: encryption } = await import('@adonisjs/core/services/encryption')
  let signed = new CookieClient(encryption.use()).sign(SESSION_COOKIE_NAME, sessionId)
  return `${SESSION_COOKIE_NAME}=${signed}`
}
