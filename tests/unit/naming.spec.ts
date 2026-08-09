import { test } from '@japa/runner'

import { generateNotebookToken, registryHostFor, spaceNameForUser } from '../../app/services/docker/naming.ts'

test.group('spaceNameForUser', () => {
  test('slugifies the email and prefixes it with the numeric id', ({ assert }) => {
    assert.equal(spaceNameForUser(7, 'Alice@Example.com'), 'pacuare-7-alice-example-com')
  })

  test('collapses punctuation runs into single dashes', ({ assert }) => {
    assert.equal(spaceNameForUser(1, 'a.b+test@x.com'), 'pacuare-1-a-b-test-x-com')
  })

  test('disambiguates two emails that would otherwise slugify identically', ({ assert }) => {
    let a = spaceNameForUser(1, 'a.b@x.com')
    let b = spaceNameForUser(2, 'a-b@x.com')
    assert.notEqual(a, b)
  })
})

test.group('registryHostFor', () => {
  test('pulls the host out of a private-registry image ref', ({ assert }) => {
    assert.equal(
      registryHostFor('packages.buildkite.com/aleks-rutins/pacuare/pacuare3-notebook:latest'),
      'packages.buildkite.com',
    )
  })

  test('recognizes a host:port ref', ({ assert }) => {
    assert.equal(registryHostFor('localhost:5000/pacuare3-notebook:latest'), 'localhost:5000')
  })

  test('recognizes bare localhost with no port', ({ assert }) => {
    assert.equal(registryHostFor('localhost/pacuare3-notebook:latest'), 'localhost')
  })

  test('returns undefined for a bare Docker Hub name, which has no registry host segment', ({ assert }) => {
    assert.equal(registryHostFor('pacuare3-notebook:latest'), undefined)
    assert.equal(registryHostFor('library/postgres:16'), undefined)
  })
})

test.group('generateNotebookToken', () => {
  test('generates a 128-character hex string, like `openssl rand -hex 64`', ({ assert }) => {
    let token = generateNotebookToken()
    assert.equal(token.length, 128)
    assert.match(token, /^[0-9a-f]+$/)
  })

  test('generates a different token on each call', ({ assert }) => {
    assert.notEqual(generateNotebookToken(), generateNotebookToken())
  })
})
