import type { HttpContext } from '@adonisjs/core/http'

import { destroyUserSpace, provisionUserSpace, updateUserSpace } from '#services/docker/provision'
import logger from '@adonisjs/core/services/logger'

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

// Routes here are stacked with `middleware.requireAuth()`, so `authUser` is
// always set.
export default class NotebookController {
  async provision({ authUser, session, response }: HttpContext) {
    try {
      await provisionUserSpace(authUser!)
      session.flash('message', 'Your notebook is ready.')
    } catch (error) {
      logger.error(error, `failed to set up notebook for ${authUser?.email}`)
      session.flash('message', `Failed to set up your notebook: ${errorMessage(error)}`)
    }
    return response.redirect('/')
  }

  async reset({ authUser, session, response }: HttpContext) {
    try {
      await provisionUserSpace(authUser!)
      session.flash('message', 'Your notebook has been reset with a fresh copy of the data.')
    } catch (error) {
      session.flash('message', `Failed to reset your notebook: ${errorMessage(error)}`)
    }
    return response.redirect('/settings')
  }

  async update({ authUser, session, response }: HttpContext) {
    try {
      await updateUserSpace(authUser!)
      session.flash('message', 'Your notebook has been updated to the latest version.')
    } catch (error) {
      session.flash('message', `Failed to update your notebook: ${errorMessage(error)}`)
    }
    return response.redirect('/settings')
  }

  async destroy({ authUser, session, response }: HttpContext) {
    await destroyUserSpace(authUser!)
    session.flash('message', 'Your notebook has been deleted.')
    return response.redirect('/settings')
  }
}
