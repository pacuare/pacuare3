import { BaseSchema } from '@adonisjs/lucid/schema'

// Bootstrap admin so the app is usable before anyone can use the admin UI
// to add authorized users. Additional admins can promote further users
// from here on.
export default class extends BaseSchema {
  async up() {
    this.defer(async (db) => {
      await db
        .table('authorized_users')
        .insert({ email: 'aleks@rutins.com', role: 'admin', added_by: 'system' })
        .onConflict('email')
        .ignore()
    })
  }

  async down() {
    this.defer(async (db) => {
      await db.from('authorized_users').where('email', 'aleks@rutins.com').delete()
    })
  }
}
