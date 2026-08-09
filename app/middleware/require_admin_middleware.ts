import type { HttpContext } from '@adonisjs/core/http'
import type { NextFn } from '@adonisjs/core/types/http'

/** Named middleware (`middleware.requireAdmin()`) -- stack after `requireAuth()`. */
export default class RequireAdminMiddleware {
  async handle(ctx: HttpContext, next: NextFn) {
    if (ctx.authUser?.role !== 'admin') {
      return ctx.response.forbidden('Forbidden')
    }
    return next()
  }
}
