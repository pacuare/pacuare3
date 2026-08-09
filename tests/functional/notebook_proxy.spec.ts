import { test } from '@japa/runner'

import { resolveNotebookTarget } from '../../app/services/notebook_proxy.ts'
import AuthorizedUser from '../../app/models/authorized_user.ts'
import Space from '../../app/models/space.ts'
import User from '../../app/models/user.ts'
import { authCookieHeader, hasTestDatabase, uniqueEmail } from '../helpers.ts'

async function createAuthorizedUser(): Promise<User> {
  let email = uniqueEmail('notebook-proxy')
  let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Notebook Proxy Test' })
  await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })
  return user
}

test.group('resolveNotebookTarget', () => {
  test('returns null with no cookie at all', async ({ assert }) => {
    assert.equal(await resolveNotebookTarget(null), null)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')

  test('returns null for a cookie that does not resolve to an authenticated session', async ({ assert }) => {
    assert.equal(await resolveNotebookTarget('pacuare_session=not-a-real-session'), null)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')

  test('returns null when the user has no space yet', async ({ assert }) => {
    let user = await createAuthorizedUser()
    let cookie = await authCookieHeader(user.id)
    assert.equal(await resolveNotebookTarget(cookie), null)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')

  test('returns null when the space exists but is not ready', async ({ assert }) => {
    let user = await createAuthorizedUser()
    await Space.create({
      userId: user.id,
      name: uniqueEmail('pending-space'),
      status: 'provisioning',
    })
    let cookie = await authCookieHeader(user.id)
    assert.equal(await resolveNotebookTarget(cookie), null)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')

  test('returns the space url and token once the space is ready', async ({ assert }) => {
    let user = await createAuthorizedUser()
    await Space.create({
      userId: user.id,
      name: uniqueEmail('ready-space'),
      status: 'ready',
      notebookUrl: 'http://172.19.0.5:8080',
      notebookToken: 'the-token',
    })
    let cookie = await authCookieHeader(user.id)

    assert.deepEqual(await resolveNotebookTarget(cookie), {
      url: 'http://172.19.0.5:8080',
      token: 'the-token',
    })
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')
})
