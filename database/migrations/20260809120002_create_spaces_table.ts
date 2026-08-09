import { BaseSchema } from '@adonisjs/lucid/schema'

export default class extends BaseSchema {
  protected tableName = 'spaces'

  async up() {
    this.schema.createTable(this.tableName, (table) => {
      table.increments('id')
      table.integer('user_id').notNullable().references('id').inTable('users').onDelete('CASCADE')
      table.text('name').notNullable().unique()
      table
        .enum('status', ['provisioning', 'ready', 'error', 'deleted'], {
          useNative: false,
          enumName: 'spaces_status',
        })
        .notNullable()
        .defaultTo('provisioning')
      // The running container backing this space, if any -- looked up
      // again on every provision/update/destroy rather than trusted as
      // always current.
      table.text('container_id').nullable()
      // Address of the space's container on the Docker network, e.g.
      // `http://172.19.0.5:8080` -- what the notebook proxy dials.
      table.text('notebook_url').nullable()
      // marimo's own access-token, generated at provision time and passed
      // to the container via env -- lets "Open notebook" log the user
      // straight in instead of landing on marimo's token prompt.
      table.text('notebook_token').nullable()
      table.text('last_error').nullable()
      table.timestamp('created_at', { useTz: true }).notNullable().defaultTo(this.now())
      table.timestamp('updated_at', { useTz: true }).notNullable().defaultTo(this.now())
    })

    this.schema.raw('create unique index spaces_user_id_idx on spaces (user_id)')
  }

  async down() {
    this.schema.dropTable(this.tableName)
  }
}
