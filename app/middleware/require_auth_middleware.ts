import type { HttpContext } from '@adonisjs/core/http'
import type { NextFn } from '@adonisjs/core/types/http'

/** Named middleware (`middleware.requireAuth()`) for routes that need a signed-in user. */
export default class RequireAuthMiddleware {
  async handle(ctx: HttpContext, next: NextFn) {
    if (!ctx.authUser) {
      return ctx.response.redirect('/')
    }
    return next()
  }
}
