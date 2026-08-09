// Proxies the embedded notebook iframe through our own origin instead of the
// space container's own address.
//
// Why: marimo authenticates with a `SameSite=Lax` session cookie, but a
// cross-site iframe never sends that cookie on anything after the first
// navigation (WS handshake, API calls) -- browsers compute SameSite
// eligibility from the whole frame ancestry, not just the immediate
// document. Every one of those requests then looks unauthenticated, marimo
// redirects to its login page, and that page hard-codes
// `X-Frame-Options: DENY`, so the iframe goes blank. Serving the notebook
// from our own origin makes the cookie first party again, and injecting a
// Bearer token server-side means we never depend on that cookie in the
// first place.
//
// This -- and everything in bin/server.ts that calls it -- runs entirely
// outside AdonisJS's own request pipeline, so `resolveNotebookTarget`
// re-derives the current session by hand: unsigning the session id cookie
// and reading its data straight off the file session store, rather than
// going through `ctx.session`. That's deliberate, not a workaround: it lets
// marimo's own request/response bodies (its kernel API, its WebSocket
// upgrades) reach it completely untouched, never passing through
// AdonisJS's bodyparser/session/shield middleware stack at all.

import * as http from 'node:http'
import * as https from 'node:https'
import { readFile, stat } from 'node:fs/promises'
import { join } from 'node:path'

import { CookieParser } from '@adonisjs/core/http'
import { MessageBuilder } from '@adonisjs/core/helpers'
import string from '@adonisjs/core/helpers/string'
import app from '@adonisjs/core/services/app'
import encryption from '@adonisjs/core/services/encryption'

import { SESSION_AGE, SESSION_COOKIE_NAME } from '#config/session'
import { verifySessionAuth, type SessionAuthValue } from '#middleware/auth_middleware'
import Space from '#models/space'

export const NOTEBOOK_PROXY_PREFIX = '/notebook/app'

export function isNotebookProxyPath(pathname: string): boolean {
  return pathname === NOTEBOOK_PROXY_PREFIX || pathname.startsWith(`${NOTEBOOK_PROXY_PREFIX}/`)
}

export interface NotebookProxyTarget {
  url: string
  token: string
}

/** Unsigns the session id cookie and reads that session's data straight off the file store's `.txt` file -- see the module doc comment for why this doesn't go through `ctx.session`. */
async function readSessionAuth(
  cookieHeader: string | null | undefined,
): Promise<SessionAuthValue | null> {
  if (!cookieHeader) return null

  let sessionId = new CookieParser(cookieHeader, encryption.use()).unsign(SESSION_COOKIE_NAME)
  if (!sessionId) return null

  let filePath = join(app.tmpPath('sessions'), `${sessionId}.txt`)

  let stats
  try {
    stats = await stat(filePath)
  } catch {
    return null
  }

  let expiresAt = stats.mtimeMs + string.seconds.parse(SESSION_AGE) * 1000
  if (Date.now() > expiresAt) return null

  let contents: string
  try {
    contents = (await readFile(filePath, 'utf-8')).trim()
  } catch {
    return null
  }
  if (!contents) return null

  let values = new MessageBuilder().verify(contents, sessionId) as Record<string, unknown> | null
  let auth = values?.auth as SessionAuthValue | undefined
  return auth ?? null
}

/** Resolves the raw `Cookie` header (from either a regular request or a Node upgrade request) to the current user's own ready space, or `null` if there isn't one. */
export async function resolveNotebookTarget(
  cookieHeader: string | null | undefined,
): Promise<NotebookProxyTarget | null> {
  let authValue = await readSessionAuth(cookieHeader)
  if (!authValue) return null

  let user = await verifySessionAuth(authValue)
  if (!user) return null

  let space = await Space.findBy('userId', user.id)
  if (!space || space.status !== 'ready' || !space.notebookUrl || !space.notebookToken) {
    return null
  }

  return { url: space.notebookUrl, token: space.notebookToken }
}

function upstreamPathFor(pathname: string, search: string): string {
  let rest = pathname.slice(NOTEBOOK_PROXY_PREFIX.length) || '/'
  return `${rest}${search}`
}

/** Path + query to dial upstream for a raw WebSocket upgrade. */
export function upstreamWsPath(requestUrl: string): string {
  let url = new URL(requestUrl, 'http://notebook-proxy.internal')
  return upstreamPathFor(url.pathname, url.search)
}

/** Proxies one regular (non-upgrade) HTTP request through to the target space's marimo server, byte-for-byte, authenticating with a Bearer token instead of relying on marimo's own cookie. */
export function proxyNotebookRequest(
  req: http.IncomingMessage,
  res: http.ServerResponse,
  target: NotebookProxyTarget,
): void {
  let url = new URL(req.url ?? '/', 'http://notebook-proxy.internal')
  let targetUrl = new URL(target.url)
  let isTls = targetUrl.protocol === 'https:'
  let requestModule = isTls ? https : http

  let headers: http.OutgoingHttpHeaders = { ...req.headers }
  delete headers.host
  // Never forward our own (or any) cookie upstream: the space runs the
  // user's own arbitrary notebook code, and our httpOnly cookie is still
  // readable by the server process it's sent to.
  delete headers.cookie
  headers.authorization = `Bearer ${target.token}`

  let proxyReq = requestModule.request(
    {
      host: targetUrl.hostname,
      port: targetUrl.port || (isTls ? 443 : 80),
      method: req.method,
      path: upstreamPathFor(url.pathname, url.search),
      headers,
    },
    (proxyRes) => {
      res.writeHead(proxyRes.statusCode ?? 502, proxyRes.headers)
      proxyRes.pipe(res)
    },
  )

  proxyReq.on('error', () => {
    if (!res.headersSent) res.writeHead(502, { 'Content-Type': 'text/plain' })
    res.end('Bad Gateway')
  })

  req.pipe(proxyReq)
}
