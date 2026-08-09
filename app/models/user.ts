import { BaseModel, column } from '@adonisjs/lucid/orm'
import { DateTime } from 'luxon'

// A cache of Google profile data for people who have signed in. Not the
// source of truth for authorization -- see AuthorizedUser.
export default class User extends BaseModel {
  static table = 'users'

  @column({ isPrimary: true })
  declare id: number

  @column()
  declare email: string

  @column()
  declare googleSub: string

  @column()
  declare name: string

  @column()
  declare pictureUrl: string | null

  @column.dateTime({ autoCreate: true })
  declare createdAt: DateTime

  @column.dateTime()
  declare lastLoginAt: DateTime | null
}
