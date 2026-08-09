import { BaseSchema } from '@adonisjs/lucid/schema'

export default class extends BaseSchema {
  protected tableName = 'authorized_users'

  async up() {
    this.schema.createTable(this.tableName, (table) => {
      table.text('email').primary()
      table
        .enum('role', ['admin', 'member'], { useNative: false, enumName: 'authorized_users_role' })
        .notNullable()
        .defaultTo('member')
      table.text('added_by').nullable()
      table.timestamp('created_at', { useTz: true }).notNullable().defaultTo(this.now())
    })
  }

  async down() {
    this.schema.dropTable(this.tableName)
  }
}
