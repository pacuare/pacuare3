import { randomUUID } from 'node:crypto'
import { mkdir, writeFile } from 'node:fs/promises'
import { join } from 'node:path'

import { MessageBuilder } from '@adonisjs/core/helpers'
import testUtils from '@adonisjs/core/services/test_utils'

import { SESSION_COOKIE_NAME } from '../config/session.ts'

/**
 * True when real Postgres connection strings were provided (as opposed to
 * the dummy values in the repo's own committed `.env.test`). DB-backed
 * tests are skipped when this is false, so `node ace test` still passes
 * with zero infrastructure; CI provisions Postgres and sets these before
 * running the suite.
 */
export const hasTestDatabase = Boolean(process.env.DATABASE_URL)
export const hasTestDataDatabase = Boolean(process.env.DATA_DATABASE_URL)

let counter = 0

/** A unique-per-call email so DB-backed tests never collide with each other. */
export function uniqueEmail(label: string): string {
  counter += 1
  return `${label}-${Date.now()}-${counter}@example.test`
}

/** Builds a `Cookie` header that authenticates as the given user id, by writing a session file directly (matching config/session.ts's file store) and signing its id the way `@adonisjs/session` signs the session cookie. */
export async function authCookieHeader(userId: number): Promise<string> {
  let sessionId = randomUUID()
  await mkdir('./tmp/sessions', { recursive: true })
  let message = new MessageBuilder().build({ auth: { userId } }, undefined, sessionId)
  await writeFile(join('./tmp/sessions', `${sessionId}.txt`), message, 'utf-8')

  if (!testUtils.isBooted) await testUtils.boot()
  let signed = testUtils.cookies.sign(SESSION_COOKIE_NAME, sessionId)
  return `${SESSION_COOKIE_NAME}=${signed}`
}
