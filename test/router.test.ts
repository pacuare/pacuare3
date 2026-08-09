import assert from 'node:assert/strict'
import { after, before, describe, it } from 'node:test'

import { authCookieHeader, hasTestDatabase, startTestServer, uniqueEmail, type TestServer } from './helpers.ts'

let server: TestServer

// Imported dynamically in `before()`, after the app has booted (via
// `startTestServer()`), rather than statically up top -- see
// test/helpers.ts's own module doc comment for why.
let AuthorizedUser: (typeof import('../app/models/authorized_user.ts'))['default']
let User: (typeof import('../app/models/user.ts'))['default']

before(async () => {
  server = await startTestServer()
  AuthorizedUser = (await import('../app/models/authorized_user.ts')).default
  User = (await import('../app/models/user.ts')).default
})

after(async () => {
  await server.close()
})

describe('home', () => {
  it('shows a sign-in link when signed out', async () => {
    let response = await server.fetch('/')

    assert.equal(response.status, 200)
    assert.match(await response.text(), /Sign in with Google/)
  })
})

describe('unknown routes', () => {
  it('404s', async () => {
    let response = await server.fetch('/this-route-does-not-exist')
    assert.equal(response.status, 404)
  })
})

describe('google sign-in', () => {
  it('GET /auth/google redirects to Google without hitting the network', async () => {
    let response = await server.fetch('/auth/google', { redirect: 'manual' })

    assert.equal(response.status, 302)
    let location = response.headers.get('Location') ?? ''
    assert.match(location, /^https:\/\/accounts\.google\.com\//)
  })
})

describe('protected routes without a session', () => {
  it('rejects GET /settings', async () => {
    let response = await server.fetch('/settings', { redirect: 'manual' })
    assert.equal(response.ok, false)
  })

  it('rejects POST /notebook/provision', async () => {
    let response = await server.fetch('/notebook/provision', { method: 'POST', redirect: 'manual' })
    assert.equal(response.ok, false)
  })

  it('rejects POST /notebook/update', async () => {
    let response = await server.fetch('/notebook/update', { method: 'POST', redirect: 'manual' })
    assert.equal(response.ok, false)
  })
})

describe('notebook iframe proxy', () => {
  it('404s for an unauthenticated request instead of falling through to routing', async () => {
    let response = await server.fetch('/notebook/app/')
    assert.equal(response.status, 404)
  })

  if (!hasTestDatabase) {
    it.skip('requires DATABASE_URL', () => {})
    return
  }

  it("404s for an authenticated user who hasn't provisioned a space", async () => {
    let email = uniqueEmail('notebook-proxy-route')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'No Space Yet' })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    let response = await server.fetch('/notebook/app/', { headers: { Cookie: cookie } })
    assert.equal(response.status, 404)
  })
})

describe('csrf protection', () => {
  if (!hasTestDatabase) {
    it.skip('requires DATABASE_URL', () => {})
    return
  }

  it('rejects a POST from an authenticated session with no csrf token', async () => {
    let email = uniqueEmail('csrf')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'CSRF Test' })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    let response = await server.fetch('/notebook/destroy', {
      method: 'POST',
      headers: { Cookie: cookie },
      redirect: 'manual',
    })

    assert.equal(response.ok, false)
  })
})

describe('settings page access control', () => {
  if (!hasTestDatabase) {
    it.skip('requires DATABASE_URL', () => {})
    return
  }

  it('lets an authenticated admin view the authorized users list', async () => {
    let email = uniqueEmail('admin')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Admin Test' })
    await AuthorizedUser.create({ email, role: 'admin', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    let response = await server.fetch('/settings', { headers: { Cookie: cookie } })

    assert.equal(response.status, 200)
    assert.match(await response.text(), new RegExp(email))
  })

  it('lets an authenticated non-admin member view their profile without user management', async () => {
    let email = uniqueEmail('member')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Member Test' })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    let response = await server.fetch('/settings', { headers: { Cookie: cookie } })

    assert.equal(response.status, 200)
    let text = await response.text()
    assert.match(text, new RegExp(email))
    assert.doesNotMatch(text, /Authorized users/)
  })

  it('rejects a non-admin POST to /admin/users with 403', async () => {
    let email = uniqueEmail('member')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Member Test' })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    let response = await server.fetch('/admin/users', {
      method: 'POST',
      headers: { Cookie: cookie },
      redirect: 'manual',
    })

    assert.equal(response.status, 403)
  })

  it('rejects a session for a user that was removed from authorized_users', async () => {
    let email = uniqueEmail('deauthorized')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'Formerly Authorized' })
    await AuthorizedUser.create({ email, role: 'admin', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    // Confirm the session works before revocation, then revoke and re-check.
    let beforeRevoke = await server.fetch('/settings', { headers: { Cookie: cookie } })
    assert.equal(beforeRevoke.status, 200)

    await AuthorizedUser.query().where('email', email).delete()

    let afterRevoke = await server.fetch('/settings', { headers: { Cookie: cookie }, redirect: 'manual' })
    assert.equal(afterRevoke.ok, false)
  })
})

describe('home page when signed in', () => {
  if (!hasTestDatabase) {
    it.skip('requires DATABASE_URL', () => {})
    return
  }

  it('offers to set up a notebook for a user with no space yet', async () => {
    let email = uniqueEmail('newmember')
    let user = await User.create({ email, googleSub: uniqueEmail('sub'), name: 'New Member' })
    await AuthorizedUser.create({ email, role: 'member', addedBy: 'test' })
    let cookie = await authCookieHeader(user.id)

    let response = await server.fetch('/', { headers: { Cookie: cookie } })

    assert.equal(response.status, 200)
    let text = await response.text()
    assert.match(text, /You have not yet initialized your notebook server\./)
    assert.match(text, /aria-label="New Member"/)
  })
})
