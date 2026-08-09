import Space from '#models/space'
import { toCsv } from '#services/csv'
import { exportPacuareRaw } from '#services/data_source'
import type { TableExport } from '#services/data_source'
import { DockerClient, NOTEBOOK_PORT, type DockerClientLike } from './client.js'
import { dockerConfig } from './config.js'
import { generateNotebookToken, registryHostFor, spaceNameForUser } from './naming.js'
import { buildTar } from './tar.js'

export { generateNotebookToken, registryHostFor, spaceNameForUser }

/** Where each space's volume is mounted inside its container. */
const DATA_PATH = '/data'

/** Builds the base64 `X-Registry-Auth` header Docker expects from plain username/password config, or `undefined` when none is configured (a public image needs none). */
function buildRegistryAuth(): string | undefined {
  if (!dockerConfig.registryUsername || !dockerConfig.registryPassword) return undefined
  let auth = {
    username: dockerConfig.registryUsername,
    password: dockerConfig.registryPassword,
    serveraddress: dockerConfig.registryServer || registryHostFor(dockerConfig.notebookImage),
  }
  return Buffer.from(JSON.stringify(auth)).toString('base64')
}

const defaultDocker = new DockerClient({
  socketPath: dockerConfig.socketPath,
  apiVersion: dockerConfig.apiVersion,
  registryAuth: buildRegistryAuth(),
})

// Only what provisioning needs from a user -- deliberately not the full
// `AppUser` shape, so this stays decoupled from the auth identity type.
export interface SpaceOwner {
  id: number
  email: string
}

/** Overridable for tests; production code never needs to pass this. */
export interface ProvisionDeps {
  docker: DockerClientLike
  exportPacuareRaw: () => Promise<TableExport>
}

const defaultDeps: ProvisionDeps = {
  docker: defaultDocker,
  exportPacuareRaw,
}

function volumeNameFor(spaceName: string): string {
  return `${spaceName}-data`
}

async function findOrCreateRecord(user: SpaceOwner, name: string): Promise<Space> {
  let existing = await Space.findBy('userId', user.id)
  if (existing) {
    existing.status = 'provisioning'
    existing.lastError = null
    await existing.save()
    return existing
  }
  return Space.create({ userId: user.id, name, status: 'provisioning' })
}

/** Removes any existing container by this name so a fresh one can take its place. Never touches the volume. */
async function clearContainer(docker: DockerClientLike, name: string): Promise<void> {
  let existing = await docker.inspectContainer(name, dockerConfig.network)
  if (!existing) return
  await docker.stopContainer(existing.id)
  await docker.removeContainer(existing.id)
}

/** Creates and starts a space's container, optionally seeding its volume with a fresh `pacuare_raw` export first. */
async function createAndStart(
  docker: DockerClientLike,
  name: string,
  token: string,
  seedCsv?: string,
): Promise<{ id: string; url: string }> {
  let { id } = await docker.createContainer(name, {
    image: dockerConfig.notebookImage,
    volumeName: volumeNameFor(name),
    volumeMountPath: DATA_PATH,
    network: dockerConfig.network,
    env: { MARIMO_TOKEN: token },
  })

  if (seedCsv !== undefined) {
    // The `.reseed` marker tells the container's entrypoint to rebuild
    // `pacuare.db` from this CSV even though one may already exist on the
    // volume from a previous container -- notebook.py is left alone either
    // way, since it isn't part of this archive.
    await docker.putArchive(
      id,
      DATA_PATH,
      buildTar([
        { path: 'pacuare_raw.csv', content: seedCsv },
        { path: '.reseed', content: '' },
      ]),
    )
  }

  await docker.startContainer(id)
  let info = await docker.inspectContainer(id, dockerConfig.network)
  if (!info?.ipAddress) {
    throw new Error(`Space container for ${name} has no address on ${dockerConfig.network}`)
  }
  return { id, url: `http://${info.ipAddress}:${NOTEBOOK_PORT}` }
}

/**
 * Creates (or fully recreates) the space for a user: a container running
 * marimo, backed by a volume seeded with a fresh copy of `pacuare_raw`.
 * Idempotent, so this also powers the "Reset" action -- calling it again
 * gives the space a fresh container and re-seeds the data, but leaves any
 * notebook code already on the volume alone.
 */
export async function provisionUserSpace(
  user: SpaceOwner,
  deps: ProvisionDeps = defaultDeps,
): Promise<void> {
  let { docker, exportPacuareRaw: exportData } = deps
  let name = spaceNameForUser(user.id, user.email)
  let record = await findOrCreateRecord(user, name)

  try {
    await docker.ensureNetwork(dockerConfig.network)
    await docker.createVolume(volumeNameFor(name))
    await docker.pullImage(dockerConfig.notebookImage)
    await clearContainer(docker, name)

    let { columns, rows } = await exportData()
    let csv = toCsv(columns, rows)
    let notebookToken = generateNotebookToken()

    let { id, url } = await createAndStart(docker, name, notebookToken, csv)

    record.status = 'ready'
    record.containerId = id
    record.notebookUrl = url
    record.notebookToken = notebookToken
    record.lastError = null
    await record.save()
  } catch (error) {
    record.status = 'error'
    record.lastError = error instanceof Error ? error.message : String(error)
    await record.save()
    throw error
  }
}

/**
 * Re-pulls the space's image and recreates its container from it, keeping
 * the same volume, token, and data -- what the settings page's "Update"
 * button calls to pick up a newer marimo/system without disturbing the
 * user's notebook or database.
 */
export async function updateUserSpace(
  user: SpaceOwner,
  deps: ProvisionDeps = defaultDeps,
): Promise<void> {
  let { docker } = deps
  let name = spaceNameForUser(user.id, user.email)
  let record = await Space.findBy('userId', user.id)
  if (!record || !record.notebookToken) {
    throw new Error('This space has not been set up yet.')
  }

  try {
    await docker.pullImage(dockerConfig.notebookImage)
    await clearContainer(docker, name)

    let { id, url } = await createAndStart(docker, name, record.notebookToken)

    record.status = 'ready'
    record.containerId = id
    record.notebookUrl = url
    record.lastError = null
    await record.save()
  } catch (error) {
    record.status = 'error'
    record.lastError = error instanceof Error ? error.message : String(error)
    await record.save()
    throw error
  }
}

export async function destroyUserSpace(
  user: SpaceOwner,
  deps: ProvisionDeps = defaultDeps,
): Promise<void> {
  let record = await Space.findBy('userId', user.id)
  if (!record) return

  let name = spaceNameForUser(user.id, user.email)
  await clearContainer(deps.docker, name)
  await deps.docker.removeVolume(volumeNameFor(name))

  record.status = 'deleted'
  record.containerId = null
  record.notebookUrl = null
  record.notebookToken = null
  await record.save()
}
