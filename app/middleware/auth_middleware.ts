import type { HttpContext } from '@adonisjs/core/http'
import type { NextFn } from '@adonisjs/core/types/http'

import AuthorizedUser from '#models/authorized_user'
import User from '#models/user'

export interface AppUser {
  id: number
  email: string
  name: string
  pictureUrl: string | null
  role: 'admin' | 'member'
}

export interface SessionAuthValue {
  userId: number
}

declare module '@adonisjs/core/http' {
  interface HttpContext {
    /** The signed-in user, re-verified against `authorized_users` this request. `null` when signed out. */
    authUser: AppUser | null
  }
}

/**
 * Resolves a session's `{ userId }` record into the current `AppUser`, or
 * `null` if the session no longer authenticates. Exported (rather than
 * inlined into the middleware) so the revocation behavior is directly
 * testable, and so `app/services/notebook_proxy.ts` -- which reads session
 * data outside of AdonisJS's own request pipeline -- can reuse it: re-checks
 * `authorized_users` on every call, so removing a user from the allowlist,
 * or demoting an admin, takes effect on their very next request, without
 * needing to touch `users`.
 */
export async function verifySessionAuth(value: SessionAuthValue): Promise<AppUser | null> {
  let user = await User.find(value.userId)
  if (!user) return null

  let authorized = await AuthorizedUser.find(user.email)
  if (!authorized) return null

  return {
    id: user.id,
    email: user.email,
    name: user.name,
    pictureUrl: user.pictureUrl,
    role: authorized.role,
  }
}

/**
 * Runs on every request and loads `ctx.authUser`, always -- unlike
 * `require_auth_middleware`, it never blocks a request, so routes that
 * behave differently for signed-in vs signed-out visitors (like the home
 * page) can read it directly.
 */
export default class AuthMiddleware {
  async handle(ctx: HttpContext, next: NextFn) {
    let value = ctx.session.get('auth') as SessionAuthValue | undefined
    ctx.authUser = value ? await verifySessionAuth(value) : null
    return next()
  }
}
