import { test } from '@japa/runner'

import AuthorizedUser from '../../app/models/authorized_user.ts'
import User from '../../app/models/user.ts'
import { authCookieHeader, hasTestDatabase, uniqueEmail } from '../helpers.ts'

test.group('home', () => {
  test('shows a sign-in link when signed out', async ({ client, assert }) => {
    let response = await client.get('/').send()

    response.assertStatus(200)
    assert.match(response.text(), /Sign in with Google/)
  })
})

test.group('unknown routes', () => {
  test('404s', async ({ client }) => {
    let response = await client.get('/this-route-does-not-exist').send()
    response.assertStatus(404)
  })
})

test.group('google sign-in', () => {
  test('GET /auth/google redirects to Google without hitting the network', async ({ client, assert }) => {
    let response = await client.get('/auth/google').redirects(0).send()

    response.assertStatus(302)
    assert.match(response.header('Location') ?? '', /^https:\/\/accounts\.google\.com\//)
  })
})

test.group('protected routes without a session', () => {
  test('rejects GET /settings', async ({ client, assert }) => {
    let response = await client.get('/settings').redirects(0).send()
    assert.isAtLeast(response.status(), 300)
  })

  test('rejects POST /notebook/provision', async ({ client, assert }) => {
    let response = await client.post('/notebook/provision').redirects(0).send()
    assert.isAtLeast(response.status(), 300)
  })

  test('rejects POST /notebook/update', async ({ client, assert }) => {
    let response = await client.post('/notebook/update').redirects(0).send()
    assert.isAtLeast(response.status(), 300)
  })
})

test.group('notebook iframe proxy', () => {
  test('404s for an unauthenticated request instead of falling through to routing', async ({ client }) => {
    let response = await client.get('/notebook/app/').send()
    response.assertStatus(404)
  })

  test("404s for an authenticated user who hasn't provisioned a space", async ({ client }) => {
    let email = uniqueEmail('notebook-proxy-route')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'No Space Yet' })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    let response = await client.get('/notebook/app/').header('Cookie', cookie).send()
    response.assertStatus(404)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')
})

test.group('csrf protection', () => {
  test('rejects a POST from an authenticated session with no csrf token', async ({ client, assert }) => {
    let email = uniqueEmail('csrf')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'CSRF Test' })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    let response = await client.post('/notebook/destroy').header('Cookie', cookie).redirects(0).send()

    assert.isAtLeast(response.status(), 300)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')
})

test.group('settings page access control', () => {
  test('lets an authenticated admin view the authorized users list', async ({ client, assert }) => {
    let email = uniqueEmail('admin')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Admin Test' })
    await AuthorizedUser.create({ email, role: 'admin', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    let response = await client.get('/settings').header('Cookie', cookie).send()

    response.assertStatus(200)
    assert.match(response.text(), new RegExp(email))
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')

  test('lets an authenticated non-admin member view their profile without user management', async ({
    client,
    assert,
  }) => {
    let email = uniqueEmail('member')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Member Test' })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    let response = await client.get('/settings').header('Cookie', cookie).send()

    response.assertStatus(200)
    let text = response.text()
    assert.match(text, new RegExp(email))
    assert.notMatch(text, /Authorized users/)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')

  test('rejects a non-admin POST to /admin/users with 403', async ({ client }) => {
    let email = uniqueEmail('member')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Member Test' })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    let response = await client.post('/admin/users').header('Cookie', cookie).redirects(0).send()

    response.assertStatus(403)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')

  test('rejects a session for a user that was removed from authorized_users', async ({ client, assert }) => {
    let email = uniqueEmail('deauthorized')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Formerly Authorized' })
    await AuthorizedUser.create({ email, role: 'admin', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    // Confirm the session works before revocation, then revoke and re-check.
    let beforeRevoke = await client.get('/settings').header('Cookie', cookie).send()
    beforeRevoke.assertStatus(200)

    await AuthorizedUser.query().where('email', email).delete()

    let afterRevoke = await client.get('/settings').header('Cookie', cookie).redirects(0).send()
    assert.isAtLeast(afterRevoke.status(), 300)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')
})

test.group('home page when signed in', () => {
  test('offers to set up a notebook for a user with no space yet', async ({ client, assert }) => {
    let email = uniqueEmail('newmember')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'New Member' })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    let response = await client.get('/').header('Cookie', cookie).send()

    response.assertStatus(200)
    let text = response.text()
    assert.match(text, /You have not yet initialized your notebook server\./)
    assert.match(text, /aria-label="New Member"/)
  }).skip(!hasTestDatabase, 'requires DATABASE_URL')
})
