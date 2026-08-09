import type { HttpContext } from '@adonisjs/core/http'
import { DateTime } from 'luxon'

import AuthorizedUser from '#models/authorized_user'
import User from '#models/user'

export default class GoogleController {
  async redirect({ ally }: HttpContext) {
    return ally.use('google').redirect()
  }

  async callback({ ally, session, response }: HttpContext) {
    let google = ally.use('google')

    // The user backed out of the Google consent screen -- not an error,
    // just send them back to a signed-out home page.
    if (google.accessDenied()) {
      return response.redirect('/')
    }

    if (google.stateMisMatch() || google.hasError()) {
      return response.redirect('/?error=google_error')
    }

    let googleUser = await google.user()
    let email = googleUser.email

    if (!email) {
      return response.redirect('/?error=google_no_email')
    }

    let authorized = await AuthorizedUser.find(email)
    if (!authorized) {
      return response.redirect('/?error=not_authorized')
    }

    let user = await User.findBy('email', email)
    if (user) {
      user.googleSub = googleUser.id
      user.name = googleUser.name || user.name
      user.pictureUrl = googleUser.avatarUrl
      user.lastLoginAt = DateTime.now()
      await user.save()
    } else {
      user = await User.create({
        email,
        googleSub: googleUser.id,
        name: googleUser.name || email,
        pictureUrl: googleUser.avatarUrl,
        lastLoginAt: DateTime.now(),
      })
    }

    session.regenerate()
    session.put('auth', { userId: user.id })

    return response.redirect('/')
  }
}
