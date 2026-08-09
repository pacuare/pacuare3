import type { HttpContext } from '@adonisjs/core/http'

import AuthorizedUser from '#models/authorized_user'
import Space from '#models/space'

// Stacked with `middleware.requireAuth()`, so `authUser` is always set.
export default class SettingsController {
  async index({ authUser, session, view }: HttpContext) {
    let user = authUser!
    let space = await Space.findBy('userId', user.id)
    let authorizedUsers =
      user.role === 'admin' ? await AuthorizedUser.query().orderBy('createdAt', 'asc') : null
    let message = session.flashMessages.get('message', null)

    return view.render('settings', { user, space: space ?? null, authorizedUsers, message })
  }
}
