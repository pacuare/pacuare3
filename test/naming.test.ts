import assert from 'node:assert/strict'
import { describe, it } from 'node:test'

import { generateNotebookToken, registryHostFor, spaceNameForUser } from '../app/services/docker/naming.ts'

describe('spaceNameForUser', () => {
  it('slugifies the email and prefixes it with the numeric id', () => {
    assert.equal(spaceNameForUser(7, 'Alice@Example.com'), 'pacuare-7-alice-example-com')
  })

  it('collapses punctuation runs into single dashes', () => {
    assert.equal(spaceNameForUser(1, 'a.b+test@x.com'), 'pacuare-1-a-b-test-x-com')
  })

  it('disambiguates two emails that would otherwise slugify identically', () => {
    let a = spaceNameForUser(1, 'a.b@x.com')
    let b = spaceNameForUser(2, 'a-b@x.com')
    assert.notEqual(a, b)
  })
})

describe('registryHostFor', () => {
  it('pulls the host out of a private-registry image ref', () => {
    assert.equal(
      registryHostFor('packages.buildkite.com/aleks-rutins/pacuare/pacuare3-notebook:latest'),
      'packages.buildkite.com',
    )
  })

  it('recognizes a host:port ref', () => {
    assert.equal(registryHostFor('localhost:5000/pacuare3-notebook:latest'), 'localhost:5000')
  })

  it('recognizes bare localhost with no port', () => {
    assert.equal(registryHostFor('localhost/pacuare3-notebook:latest'), 'localhost')
  })

  it('returns undefined for a bare Docker Hub name, which has no registry host segment', () => {
    assert.equal(registryHostFor('pacuare3-notebook:latest'), undefined)
    assert.equal(registryHostFor('library/postgres:16'), undefined)
  })
})

describe('generateNotebookToken', () => {
  it('generates a 128-character hex string, like `openssl rand -hex 64`', () => {
    let token = generateNotebookToken()
    assert.equal(token.length, 128)
    assert.ok(/^[0-9a-f]+$/.test(token))
  })

  it('generates a different token on each call', () => {
    assert.notEqual(generateNotebookToken(), generateNotebookToken())
  })
})
