import type { HttpContext } from '@adonisjs/core/http'

import Space from '#models/space'

export default class HomeController {
  async index({ request, session, view, authUser }: HttpContext) {
    let error = (request.qs().error as string | undefined) ?? null
    let message = session.flashMessages.get('message', null)

    let space = authUser ? await Space.findBy('userId', authUser.id) : null

    return view.render('home', { user: authUser, space: space ?? null, error, message })
  }
}
