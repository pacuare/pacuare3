import assert from 'node:assert/strict'
import { after, before, describe, it } from 'node:test'

import { spaceNameForUser } from '../app/services/docker/naming.ts'
import type { CreateContainerOptions, DockerClientLike } from '../app/services/docker/client.ts'
import { bootApp, hasTestDatabase, stopApp, uniqueEmail } from './helpers.ts'

describe('provisionUserSpace / updateUserSpace / destroyUserSpace', () => {
  if (!hasTestDatabase) {
    it.skip('requires DATABASE_URL', () => {})
    return
  }

  // Imported dynamically, after `bootApp()`, rather than statically up top:
  // these pull in Lucid models and DB-touching services, which -- like
  // every AdonisJS service -- assume the app has already booted by the
  // time they're imported.
  let provisionUserSpace: (typeof import('../app/services/docker/provision.ts'))['provisionUserSpace']
  let updateUserSpace: (typeof import('../app/services/docker/provision.ts'))['updateUserSpace']
  let destroyUserSpace: (typeof import('../app/services/docker/provision.ts'))['destroyUserSpace']
  let Space: (typeof import('../app/models/space.ts'))['default']
  let User: (typeof import('../app/models/user.ts'))['default']

  before(async () => {
    await bootApp()
    ;({ provisionUserSpace, updateUserSpace, destroyUserSpace } = await import(
      '../app/services/docker/provision.ts'
    ))
    Space = (await import('../app/models/space.ts')).default
    User = (await import('../app/models/user.ts')).default
  })

  after(() => stopApp())

  async function createTestUser(): Promise<InstanceType<typeof User>> {
    return User.create({ email: uniqueEmail('provision'), googleSub: uniqueEmail('sub'), name: 'Test User' })
  }

  interface FakeDocker {
    docker: DockerClientLike
    createContainerCalls: { name: string; options: CreateContainerOptions }[]
    putArchiveCalls: { id: string; path: string; tar: Buffer }[]
    pullImageCalls: string[]
  }

  function fakeDocker(overrides: Partial<DockerClientLike> = {}): FakeDocker {
    let container: { id: string; ipAddress: string } | null = null
    let createContainerCalls: FakeDocker['createContainerCalls'] = []
    let putArchiveCalls: FakeDocker['putArchiveCalls'] = []
    let pullImageCalls: string[] = []

    let docker: DockerClientLike = {
      async ensureNetwork() {},
      async createVolume() {},
      async removeVolume() {},
      async inspectContainer() {
        return container ? { id: container.id, running: true, ipAddress: container.ipAddress } : null
      },
      async createContainer(name, options) {
        createContainerCalls.push({ name, options })
        container = { id: `c-${name}-${createContainerCalls.length}`, ipAddress: '172.19.0.5' }
        return { id: container.id }
      },
      async startContainer() {},
      async stopContainer() {},
      async removeContainer() {
        container = null
      },
      async putArchive(id, path, tar) {
        putArchiveCalls.push({ id, path, tar })
      },
      async pullImage(image) {
        pullImageCalls.push(image)
      },
      ...overrides,
    }

    return { docker, createContainerCalls, putArchiveCalls, pullImageCalls }
  }

  it('creates a ready space row on success, seeded with the exported data', async () => {
    let user = await createTestUser()
    let fake = fakeDocker()
    let deps = {
      docker: fake.docker,
      exportPacuareRaw: async () => ({ columns: ['id'], rows: [['1']] }),
    }

    await provisionUserSpace(user, deps)

    let record = await Space.findBy('userId', user.id)
    assert.ok(record)
    assert.equal(record!.status, 'ready')
    assert.equal(record!.name, spaceNameForUser(user.id, user.email))
    assert.equal(record!.notebookUrl, 'http://172.19.0.5:8080')
    assert.ok(record!.notebookToken)
    assert.ok(record!.containerId)

    // The generated token is passed to the container via env and stored
    // alongside the space record so the same value authenticates it.
    assert.equal(fake.createContainerCalls.length, 1)
    assert.equal(fake.createContainerCalls[0]!.options.env?.MARIMO_TOKEN, record!.notebookToken)
    assert.equal(fake.createContainerCalls[0]!.options.volumeName, `${record!.name}-data`)

    assert.equal(fake.putArchiveCalls.length, 1)
    assert.equal(fake.putArchiveCalls[0]!.path, '/data')
    let tarText = fake.putArchiveCalls[0]!.tar.toString('utf8')
    assert.ok(tarText.includes('pacuare_raw.csv'))
    assert.ok(tarText.includes('.reseed'))
  })

  it('is idempotent: calling it again re-provisions the same space with a fresh container', async () => {
    let user = await createTestUser()
    let fake = fakeDocker()
    let deps = { docker: fake.docker, exportPacuareRaw: async () => ({ columns: [], rows: [] }) }

    await provisionUserSpace(user, deps)
    let first = await Space.findBy('userId', user.id)

    await provisionUserSpace(user, deps)
    let second = await Space.findBy('userId', user.id)

    assert.equal(first!.id, second!.id)
    assert.equal(second!.status, 'ready')
    assert.equal(fake.createContainerCalls.length, 2)
    // A fresh container each time means a fresh token each time too.
    assert.notEqual(first!.notebookToken, second!.notebookToken)
  })

  it('records the failure and re-throws when a Docker call fails', async () => {
    let user = await createTestUser()
    let deps = {
      docker: fakeDocker({
        async pullImage() {
          throw new Error('boom')
        },
      }).docker,
      exportPacuareRaw: async () => ({ columns: [], rows: [] }),
    }

    await assert.rejects(() => provisionUserSpace(user, deps))

    let record = await Space.findBy('userId', user.id)
    assert.equal(record!.status, 'error')
    assert.equal(record!.lastError, 'boom')
  })

  it('update keeps the existing token, pulls the image, and recreates the container', async () => {
    let user = await createTestUser()
    let fake = fakeDocker()
    let deps = { docker: fake.docker, exportPacuareRaw: async () => ({ columns: [], rows: [] }) }

    await provisionUserSpace(user, deps)
    let before = await Space.findBy('userId', user.id)

    await updateUserSpace(user, deps)
    let after = await Space.findBy('userId', user.id)

    assert.equal(after!.notebookToken, before!.notebookToken)
    assert.equal(after!.status, 'ready')
    assert.deepEqual(fake.pullImageCalls, [fake.pullImageCalls[0], fake.pullImageCalls[0]])
    // update doesn't re-seed data: no second putArchive beyond the initial provision.
    assert.equal(fake.putArchiveCalls.length, 1)
    assert.equal(fake.createContainerCalls.length, 2)
  })

  it('update fails clearly when the space was never provisioned', async () => {
    let user = await createTestUser()
    let deps = { docker: fakeDocker().docker, exportPacuareRaw: async () => ({ columns: [], rows: [] }) }

    await assert.rejects(() => updateUserSpace(user, deps), /has not been set up/)
  })

  it('destroy stops and removes the container, removes the volume, and clears the record', async () => {
    let user = await createTestUser()
    let stoppedIds: string[] = []
    let removedContainerIds: string[] = []
    let removedVolumes: string[] = []
    let fake = fakeDocker({
      async stopContainer(id) {
        stoppedIds.push(id)
      },
      async removeContainer(id) {
        removedContainerIds.push(id)
      },
      async removeVolume(name) {
        removedVolumes.push(name)
      },
    })
    let deps = { docker: fake.docker, exportPacuareRaw: async () => ({ columns: [], rows: [] }) }
    await provisionUserSpace(user, deps)
    let provisioned = await Space.findBy('userId', user.id)

    await destroyUserSpace(user, deps)

    let record = await Space.findBy('userId', user.id)
    assert.equal(record!.status, 'deleted')
    assert.equal(record!.notebookUrl, null)
    assert.equal(record!.notebookToken, null)
    assert.equal(record!.containerId, null)
    assert.deepEqual(stoppedIds, [provisioned!.containerId])
    assert.deepEqual(removedContainerIds, [provisioned!.containerId])
    assert.deepEqual(removedVolumes, [`${spaceNameForUser(user.id, user.email)}-data`])
  })

  it('destroy is a no-op when the user never provisioned a space', async () => {
    let user = await createTestUser()
    await destroyUserSpace(user, {
      docker: fakeDocker({
        async removeVolume() {
          throw new Error('should not be called')
        },
      }).docker,
      exportPacuareRaw: async () => ({ columns: [], rows: [] }),
    })

    let record = await Space.findBy('userId', user.id)
    assert.equal(record, null)
  })
})
