import type { HttpContext } from '@adonisjs/core/http'

import AuthorizedUser from '#models/authorized_user'
import { addUserValidator, roleValidator } from '#validators/admin'

// Stacked with `middleware.requireAuth()` and `middleware.requireAdmin()`.
export default class AdminController {
  async addUser({ request, authUser, session, response }: HttpContext) {
    let admin = authUser!

    let payload
    try {
      payload = await addUserValidator.validate(request.all())
    } catch {
      session.flash('message', 'Enter a valid email address and role.')
      return response.redirect('/settings')
    }

    let email = payload.email.toLowerCase()
    let existing = await AuthorizedUser.find(email)
    if (existing) {
      existing.role = payload.role
      await existing.save()
    } else {
      await AuthorizedUser.create({ email, role: payload.role, addedBy: admin.email })
    }

    session.flash('message', `Added ${email} as ${payload.role}.`)
    return response.redirect('/settings')
  }

  async setRole({ request, params, authUser, session, response }: HttpContext) {
    let admin = authUser!
    let targetEmail = decodeURIComponent(params.email)

    let payload
    try {
      payload = await roleValidator.validate(request.all())
    } catch {
      session.flash('message', 'Invalid role.')
      return response.redirect('/settings')
    }

    if (targetEmail === admin.email && payload.role !== 'admin') {
      session.flash('message', 'You cannot remove your own admin role.')
      return response.redirect('/settings')
    }

    await AuthorizedUser.query().where('email', targetEmail).update({ role: payload.role })
    session.flash('message', `Updated ${targetEmail} to ${payload.role}.`)
    return response.redirect('/settings')
  }

  async removeUser({ params, authUser, session, response }: HttpContext) {
    let admin = authUser!
    let targetEmail = decodeURIComponent(params.email)

    if (targetEmail === admin.email) {
      session.flash('message', 'You cannot remove yourself from the authorized list.')
      return response.redirect('/settings')
    }

    await AuthorizedUser.query().where('email', targetEmail).delete()
    session.flash('message', `Removed ${targetEmail}.`)
    return response.redirect('/settings')
  }
}
