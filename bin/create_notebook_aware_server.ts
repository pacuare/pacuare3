/*
|--------------------------------------------------------------------------
| Notebook-proxy-aware HTTP server factory
|--------------------------------------------------------------------------
|
| Wraps a request handler (normally AdonisJS's own `server.handle`) in a
| plain Node `http.Server` so `/notebook/app/*` -- the embedded marimo
| iframe -- can be proxied straight through to the current user's space,
| both for regular requests and for the kernel/LSP/terminal WebSocket
| upgrades, entirely ahead of AdonisJS's router and middleware stack. See
| `app/services/notebook_proxy.ts` for the reasoning and the proxying
| logic itself.
|
| Pulled out of bin/server.ts so `test/helpers.ts` can boot the exact same
| server for integration tests -- notebook-proxy interception included --
| without needing a real Docker daemon or marimo behind it for anything
| that doesn't actually require one.
|
*/

import * as http from 'node:http'
import * as https from 'node:https'

import type * as NotebookProxyModule from '#services/notebook_proxy'

function formatHeaderLines(rawHeaders: string[]): string {
  let lines = ''
  for (let i = 0; i < rawHeaders.length; i += 2) {
    lines += `${rawHeaders[i]}: ${rawHeaders[i + 1]}\r\n`
  }
  return lines
}

export function createNotebookAwareServer(
  handler: (req: http.IncomingMessage, res: http.ServerResponse) => unknown,
  notebookProxy: typeof NotebookProxyModule,
): http.Server {
  let server = http.createServer((req, res) => {
    let url = new URL(req.url ?? '/', 'http://notebook-proxy.internal')
    if (!notebookProxy.isNotebookProxyPath(url.pathname)) {
      handler(req, res)
      return
    }

    notebookProxy.resolveNotebookTarget(req.headers.cookie).then(
      (target) => {
        if (!target) {
          res.writeHead(404, { 'Content-Type': 'text/plain' })
          res.end('Not Found')
          return
        }
        notebookProxy.proxyNotebookRequest(req, res, target)
      },
      () => {
        res.writeHead(502, { 'Content-Type': 'text/plain' })
        res.end('Bad Gateway')
      },
    )
  })

  // WebSocket upgrades (marimo's kernel connection, LSP, terminal) are only
  // ever exposed to Node as a raw socket event, so they're proxied by hand
  // here rather than through any fetch/Request-based layer.
  server.on('upgrade', (req, clientSocket, head) => {
    clientSocket.on('error', () => clientSocket.destroy())

    let url = new URL(req.url ?? '/', 'http://notebook-proxy.internal')
    if (!notebookProxy.isNotebookProxyPath(url.pathname)) {
      clientSocket.destroy()
      return
    }

    notebookProxy.resolveNotebookTarget(req.headers.cookie).then((target) => {
      if (!target) {
        clientSocket.end('HTTP/1.1 404 Not Found\r\n\r\n')
        return
      }

      let targetUrl = new URL(target.url)
      let isTls = targetUrl.protocol === 'https:'
      let requestModule = isTls ? https : http

      let headers: http.OutgoingHttpHeaders = { ...req.headers }
      delete headers.host
      delete headers.cookie
      headers.authorization = `Bearer ${target.token}`

      let proxyReq = requestModule.request({
        host: targetUrl.hostname,
        port: targetUrl.port || (isTls ? 443 : 80),
        method: req.method,
        path: notebookProxy.upstreamWsPath(req.url ?? '/'),
        headers,
      })

      proxyReq.on('upgrade', (proxyRes, proxySocket, proxyHead) => {
        clientSocket.write(`HTTP/1.1 ${proxyRes.statusCode} ${proxyRes.statusMessage}\r\n`)
        clientSocket.write(formatHeaderLines(proxyRes.rawHeaders))
        clientSocket.write('\r\n')

        if (head.length > 0) proxySocket.write(head)
        if (proxyHead.length > 0) clientSocket.write(proxyHead)

        proxySocket.on('error', () => clientSocket.destroy())
        proxySocket.pipe(clientSocket)
        clientSocket.pipe(proxySocket)
      })

      // marimo rejected the handshake outright (e.g. a 4xx) instead of
      // upgrading -- relay its response instead of leaving the client
      // hanging.
      proxyReq.on('response', (proxyRes) => {
        clientSocket.write(`HTTP/1.1 ${proxyRes.statusCode} ${proxyRes.statusMessage}\r\n`)
        clientSocket.write(formatHeaderLines(proxyRes.rawHeaders))
        clientSocket.write('\r\n')
        proxyRes.pipe(clientSocket)
      })

      proxyReq.on('error', () => clientSocket.destroy())
      proxyReq.end()
    })
  })

  return server
}
