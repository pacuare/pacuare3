/*
|--------------------------------------------------------------------------
| HTTP kernel file
|--------------------------------------------------------------------------
|
| The HTTP kernel file registers the middleware used by the app, in the
| order they should run. `/notebook/app/*` (the embedded marimo iframe) is
| deliberately NOT wired up as an AdonisJS route at all -- see
| `bin/server.ts` and `app/services/notebook_proxy.ts` for why it's proxied
| at the raw Node HTTP server level instead, ahead of this whole stack.
|
*/

import router from '@adonisjs/core/services/router'
import server from '@adonisjs/core/services/server'

server.use([() => import('@adonisjs/static/static_middleware')])

router.use([
  () => import('@adonisjs/core/bodyparser_middleware'),
  () => import('@adonisjs/session/session_middleware'),
  () => import('@adonisjs/shield/shield_middleware'),
  () => import('#middleware/auth_middleware'),
])

export const middleware = router.named({
  requireAuth: () => import('#middleware/require_auth_middleware'),
  requireAdmin: () => import('#middleware/require_admin_middleware'),
})
