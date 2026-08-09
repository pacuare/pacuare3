// Pure, dependency-free helpers split out of ./provision.ts so they (and
// their tests) don't need a booted app -- provision.ts itself pulls in env
// validation and Lucid models at import time, which need a real app boot.

import { randomBytes } from 'node:crypto'

/** Equivalent to `openssl rand -hex 64`: 64 random bytes, hex-encoded. */
export function generateNotebookToken(): string {
  return randomBytes(64).toString('hex')
}

export function spaceNameForUser(id: number, email: string): string {
  let slug = email
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 40)
  // The numeric id (unique per user) guards against two different emails
  // sanitizing down to the same slug and colliding on one space.
  return `pacuare-${id}-${slug}`
}

/** The registry host portion of an image ref, e.g. `packages.buildkite.com` out of `packages.buildkite.com/org/repo:tag` -- `undefined` for a bare Docker Hub name like `postgres:16` or `library/postgres:16`. */
export function registryHostFor(image: string): string | undefined {
  let slashIndex = image.indexOf('/')
  // No `/` at all means no registry/namespace component -- just `repo:tag`,
  // where the colon is the tag separator, not part of a `host:port`.
  if (slashIndex === -1) return undefined

  let firstSegment = image.slice(0, slashIndex)
  let looksLikeHost =
    firstSegment.includes('.') || firstSegment.includes(':') || firstSegment === 'localhost'
  return looksLikeHost ? firstSegment : undefined
}
