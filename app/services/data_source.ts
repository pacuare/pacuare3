import db from '@adonisjs/lucid/services/db'

// Reads from the separate, read-only "data" database connection (see
// config/database.ts) holding the canonical `pacuare_raw` table. This app
// only reads from it, to seed new spaces -- never migrated by this app.

export interface TableExport {
  columns: string[]
  rows: unknown[][]
}

export async function exportPacuareRaw(): Promise<TableExport> {
  let result = await db.connection('data').rawQuery('select * from pacuare_raw')
  let columns: string[] = result.fields.map((field: { name: string }) => field.name)
  let rows: unknown[][] = result.rows.map((row: Record<string, unknown>) =>
    columns.map((column) => row[column]),
  )
  return { columns, rows }
}
