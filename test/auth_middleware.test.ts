import assert from 'node:assert/strict'
import { after, before, describe, it } from 'node:test'

import { bootApp, hasTestDatabase, stopApp, uniqueEmail } from './helpers.ts'

describe('verifySessionAuth', () => {
  if (!hasTestDatabase) {
    it.skip('requires DATABASE_URL', () => {})
    return
  }

  // Imported dynamically, after `bootApp()`, rather than statically up top:
  // these pull in Lucid models, which -- like every AdonisJS service --
  // assume the app has already booted by the time they're imported.
  let verifySessionAuth: (typeof import('../app/middleware/auth_middleware.ts'))['verifySessionAuth']
  let AuthorizedUser: (typeof import('../app/models/authorized_user.ts'))['default']
  let User: (typeof import('../app/models/user.ts'))['default']

  before(async () => {
    await bootApp()
    ;({ verifySessionAuth } = await import('../app/middleware/auth_middleware.ts'))
    AuthorizedUser = (await import('../app/models/authorized_user.ts')).default
    User = (await import('../app/models/user.ts')).default
  })

  after(() => stopApp())

  it('returns null for an unknown session userId', async () => {
    let result = await verifySessionAuth({ userId: -1 })
    assert.equal(result, null)
  })

  it('returns null when the user exists but is not on the authorized list', async () => {
    let email = uniqueEmail('unauthorized')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Nobody' })

    let result = await verifySessionAuth({ userId: user.id })
    assert.equal(result, null)
  })

  it('returns the AppUser, with role from authorized_users, when authorized', async () => {
    let email = uniqueEmail('member')
    let user = await User.create({
      email,
      googleSub: uniqueEmail('sub'),
      name: 'Member Person',
      pictureUrl: 'https://pic',
    })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })

    let result = await verifySessionAuth({ userId: user.id })

    assert.ok(result)
    assert.equal(result!.email, email)
    assert.equal(result!.role, 'member')
    assert.equal(result!.pictureUrl, 'https://pic')
  })

  it('stops authenticating the moment the email is removed from authorized_users', async () => {
    let email = uniqueEmail('revoked')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Soon Revoked' })
    await AuthorizedUser.create({ email, role: 'admin', addedBy: 'test' })

    let beforeRevoke = await verifySessionAuth({ userId: user.id })
    assert.ok(beforeRevoke)
    assert.equal(beforeRevoke!.role, 'admin')

    await AuthorizedUser.query().where('email', email).delete()

    let afterRevoke = await verifySessionAuth({ userId: user.id })
    assert.equal(afterRevoke, null)
  })
})
