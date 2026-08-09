import type { HttpContext } from '@adonisjs/core/http'

export default class AuthController {
  async logout({ session, response }: HttpContext) {
    session.forget('auth')
    session.regenerate()
    return response.redirect('/')
  }
}
