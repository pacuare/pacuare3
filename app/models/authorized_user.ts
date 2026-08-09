import { BaseModel, column } from '@adonisjs/lucid/orm'
import { DateTime } from 'luxon'

// The allowlist of who may sign in, and their role. This is the single
// source of truth for authorization -- `User` is just a cache of Google
// profile data for people who have actually signed in.
export default class AuthorizedUser extends BaseModel {
  static table = 'authorized_users'

  // `email` is the primary key and never DB-generated, so Lucid needs to be
  // told not to expect an auto-incrementing id back from an insert.
  static selfAssignPrimaryKey = true

  @column({ isPrimary: true })
  declare email: string

  @column()
  declare role: 'admin' | 'member'

  @column()
  declare addedBy: string | null

  @column.dateTime({ autoCreate: true })
  declare createdAt: DateTime
}
