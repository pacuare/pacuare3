import assert from 'node:assert/strict'
import * as http from 'node:http'
import { after, before, describe, it } from 'node:test'

import { bootApp, hasTestDatabase, stopApp, uniqueEmail, authCookieHeader } from './helpers.ts'

// Imported dynamically in the top-level `before()` below, after `bootApp()`,
// rather than statically up top: `#services/notebook_proxy` pulls in
// `@adonisjs/core/services/encryption`, which -- like every AdonisJS
// service -- assumes the app has already booted by the time it's imported.
let notebookProxy: typeof import('../app/services/notebook_proxy.ts')

before(async () => {
  await bootApp()
  notebookProxy = await import('../app/services/notebook_proxy.ts')
})

after(() => stopApp())

describe('isNotebookProxyPath', () => {
  it('matches the bare prefix and anything nested under it', () => {
    assert.ok(notebookProxy.isNotebookProxyPath('/notebook/app'))
    assert.ok(notebookProxy.isNotebookProxyPath('/notebook/app/'))
    assert.ok(notebookProxy.isNotebookProxyPath('/notebook/app/ws'))
    assert.ok(notebookProxy.isNotebookProxyPath('/notebook/app/api/kernel/execute'))
  })

  it('does not match unrelated paths, including near-miss prefixes', () => {
    assert.equal(notebookProxy.isNotebookProxyPath('/notebook/provision'), false)
    assert.equal(notebookProxy.isNotebookProxyPath('/notebook/appendix'), false)
    assert.equal(notebookProxy.isNotebookProxyPath('/'), false)
  })
})

describe('upstreamWsPath', () => {
  it('strips the proxy prefix and keeps the query string', () => {
    assert.equal(notebookProxy.upstreamWsPath('/notebook/app/ws?session_id=abc'), '/ws?session_id=abc')
  })

  it('maps the bare prefix to the upstream root', () => {
    assert.equal(notebookProxy.upstreamWsPath('/notebook/app'), '/')
    assert.equal(notebookProxy.upstreamWsPath('/notebook/app/'), '/')
  })
})

describe('resolveNotebookTarget', () => {
  if (!hasTestDatabase) {
    it.skip('requires DATABASE_URL', () => {})
    return
  }

  let AuthorizedUser: (typeof import('../app/models/authorized_user.ts'))['default']
  let Space: (typeof import('../app/models/space.ts'))['default']
  let User: (typeof import('../app/models/user.ts'))['default']

  before(async () => {
    AuthorizedUser = (await import('../app/models/authorized_user.ts')).default
    Space = (await import('../app/models/space.ts')).default
    User = (await import('../app/models/user.ts')).default
  })

  async function createAuthorizedUser(): Promise<InstanceType<typeof User>> {
    let email = uniqueEmail('notebook-proxy')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Notebook Proxy Test' })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })
    return user
  }

  it('returns null with no cookie at all', async () => {
    assert.equal(await notebookProxy.resolveNotebookTarget(null), null)
  })

  it('returns null for a cookie that does not resolve to an authenticated session', async () => {
    assert.equal(await notebookProxy.resolveNotebookTarget('pacuare_session=not-a-real-session'), null)
  })

  it('returns null when the user has no space yet', async () => {
    let user = await createAuthorizedUser()
    let cookie = await authCookieHeader(user.id)
    assert.equal(await notebookProxy.resolveNotebookTarget(cookie), null)
  })

  it('returns null when the space exists but is not ready', async () => {
    let user = await createAuthorizedUser()
    await Space.create({
      userId: user.id,
      name: uniqueEmail('pending-space'),
      status: 'provisioning',
    })
    let cookie = await authCookieHeader(user.id)
    assert.equal(await notebookProxy.resolveNotebookTarget(cookie), null)
  })

  it('returns the space url and token once the space is ready', async () => {
    let user = await createAuthorizedUser()
    await Space.create({
      userId: user.id,
      name: uniqueEmail('ready-space'),
      status: 'ready',
      notebookUrl: 'http://172.19.0.5:8080',
      notebookToken: 'the-token',
    })
    let cookie = await authCookieHeader(user.id)

    assert.deepEqual(await notebookProxy.resolveNotebookTarget(cookie), {
      url: 'http://172.19.0.5:8080',
      token: 'the-token',
    })
  })
})

describe('proxyNotebookRequest', () => {
  it('injects a Bearer token, strips the incoming cookie, and forwards the sub-path', async () => {
    let seen: { url: string; method?: string; headers: http.IncomingHttpHeaders } | undefined

    let upstream = http.createServer((req, res) => {
      let chunks: Buffer[] = []
      req.on('data', (chunk: Buffer) => chunks.push(chunk))
      req.on('end', () => {
        seen = { url: req.url ?? '', method: req.method, headers: req.headers }
        res.writeHead(200, { 'Content-Type': 'text/plain' })
        res.end('ok')
      })
    })
    await new Promise<void>((resolve) => upstream.listen(0, '127.0.0.1', resolve))
    let upstreamAddress = upstream.address()
    if (!upstreamAddress || typeof upstreamAddress === 'string') throw new Error('expected a port')

    let frontend = http.createServer((req, res) => {
      notebookProxy.proxyNotebookRequest(req, res, {
        url: `http://127.0.0.1:${upstreamAddress.port}`,
        token: 'space-token',
      })
    })
    await new Promise<void>((resolve) => frontend.listen(0, '127.0.0.1', resolve))
    let frontendAddress = frontend.address()
    if (!frontendAddress || typeof frontendAddress === 'string') throw new Error('expected a port')

    let response = await fetch(
      `http://127.0.0.1:${frontendAddress.port}/notebook/app/api/kernel/execute?x=1`,
      {
        method: 'POST',
        headers: { Cookie: 'pacuare_session=secret', 'Content-Type': 'application/json' },
        body: JSON.stringify({ cell: '1' }),
      },
    )

    assert.equal(response.status, 200)
    assert.equal(seen?.url, '/api/kernel/execute?x=1')
    assert.equal(seen?.method, 'POST')
    assert.equal(seen?.headers.authorization, 'Bearer space-token')
    assert.equal(seen?.headers.cookie, undefined)

    await new Promise<void>((resolve) => frontend.close(() => resolve()))
    await new Promise<void>((resolve) => upstream.close(() => resolve()))
  })
})
