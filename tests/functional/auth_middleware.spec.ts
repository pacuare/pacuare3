import { test } from '@japa/runner'

import { verifySessionAuth } from '../../app/middleware/auth_middleware.ts'
import AuthorizedUser from '../../app/models/authorized_user.ts'
import User from '../../app/models/user.ts'
import { hasTestDatabase, uniqueEmail } from '../helpers.ts'

test.group('verifySessionAuth', () => {
  test('returns null for an unknown session userId', async ({ assert }) => {
    let result = await verifySessionAuth({ userId: -1 })
    assert.equal(result, null)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')

  test('returns null when the user exists but is not on the authorized list', async ({ assert }) => {
    let email = uniqueEmail('unauthorized')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Nobody' })

    let result = await verifySessionAuth({ userId: user.id })
    assert.equal(result, null)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')

  test('returns the AppUser, with role from authorized_users, when authorized', async ({ assert }) => {
    let email = uniqueEmail('member')
    let user = await User.create({
      email,
      googleSub: uniqueEmail('sub'),
      name: 'Member Person',
      pictureUrl: 'https://pic',
    })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })

    let result = await verifySessionAuth({ userId: user.id })

    assert.isNotNull(result)
    assert.equal(result!.email, email)
    assert.equal(result!.role, 'member')
    assert.equal(result!.pictureUrl, 'https://pic')
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')

  test('stops authenticating the moment the email is removed from authorized_users', async ({ assert }) => {
    let email = uniqueEmail('revoked')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Soon Revoked' })
    await AuthorizedUser.create({ email, role: 'admin', addedBy: 'test' })

    let beforeRevoke = await verifySessionAuth({ userId: user.id })
    assert.isNotNull(beforeRevoke)
    assert.equal(beforeRevoke!.role, 'admin')

    await AuthorizedUser.query().where('email', email).delete()

    let afterRevoke = await verifySessionAuth({ userId: user.id })
    assert.equal(afterRevoke, null)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')
})
