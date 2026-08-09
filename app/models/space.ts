import { BaseModel, column } from '@adonisjs/lucid/orm'
import { DateTime } from 'luxon'

// A user's personal Docker-backed sandbox: one container running marimo,
// backed by one volume holding its SQLite database and notebook code. Named
// "space" (rather than e.g. "sandbox") because sharing -- letting more than
// one user work in the same space -- is the next thing built on top of this.
export default class Space extends BaseModel {
  static table = 'spaces'

  @column({ isPrimary: true })
  declare id: number

  @column()
  declare userId: number

  @column()
  declare name: string

  @column()
  declare status: 'provisioning' | 'ready' | 'error' | 'deleted'

  // The running container backing this space, if any -- looked up again on
  // every provision/update/destroy rather than trusted as always current.
  @column()
  declare containerId: string | null

  // Address of the space's container on the Docker network, e.g.
  // `http://172.19.0.5:8080` -- what the notebook proxy dials.
  @column()
  declare notebookUrl: string | null

  // marimo's own access-token, generated at provision time and passed to
  // the container via env -- lets the "Open notebook" link log the user
  // straight in instead of landing on marimo's token prompt.
  @column()
  declare notebookToken: string | null

  @column()
  declare lastError: string | null

  @column.dateTime({ autoCreate: true })
  declare createdAt: DateTime

  @column.dateTime({ autoCreate: true, autoUpdate: true })
  declare updatedAt: DateTime
}
