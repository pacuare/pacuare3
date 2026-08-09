import * as http from 'node:http'
import { test } from '@japa/runner'

import {
  isNotebookProxyPath,
  proxyNotebookRequest,
  upstreamWsPath,
} from '../../app/services/notebook_proxy.ts'

test.group('isNotebookProxyPath', () => {
  test('matches the bare prefix and anything nested under it', ({ assert }) => {
    assert.isTrue(isNotebookProxyPath('/notebook/app'))
    assert.isTrue(isNotebookProxyPath('/notebook/app/'))
    assert.isTrue(isNotebookProxyPath('/notebook/app/ws'))
    assert.isTrue(isNotebookProxyPath('/notebook/app/api/kernel/execute'))
  })

  test('does not match unrelated paths, including near-miss prefixes', ({ assert }) => {
    assert.equal(isNotebookProxyPath('/notebook/provision'), false)
    assert.equal(isNotebookProxyPath('/notebook/appendix'), false)
    assert.equal(isNotebookProxyPath('/'), false)
  })
})

test.group('upstreamWsPath', () => {
  test('strips the proxy prefix and keeps the query string', ({ assert }) => {
    assert.equal(upstreamWsPath('/notebook/app/ws?session_id=abc'), '/ws?session_id=abc')
  })

  test('maps the bare prefix to the upstream root', ({ assert }) => {
    assert.equal(upstreamWsPath('/notebook/app'), '/')
    assert.equal(upstreamWsPath('/notebook/app/'), '/')
  })
})

test.group('proxyNotebookRequest', () => {
  test('injects a Bearer token, strips the incoming cookie, and forwards the sub-path', async ({
    assert,
  }) => {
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
      proxyNotebookRequest(req, res, {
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
    assert.isUndefined(seen?.headers.cookie)

    await new Promise<void>((resolve) => frontend.close(() => resolve()))
    await new Promise<void>((resolve) => upstream.close(() => resolve()))
  })
})
