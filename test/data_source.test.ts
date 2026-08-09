import assert from 'node:assert/strict'
import { after, before, describe, it } from 'node:test'

import { bootApp, hasTestDataDatabase, stopApp } from './helpers.ts'

describe('exportPacuareRaw', () => {
  if (!hasTestDataDatabase) {
    it.skip('requires DATA_DATABASE_URL', () => {})
    return
  }

  let exportPacuareRaw: (typeof import('../app/services/data_source.ts'))['exportPacuareRaw']

  before(async () => {
    await bootApp()
    ;({ exportPacuareRaw } = await import('../app/services/data_source.ts'))
  })

  after(() => stopApp())

  it('reads columns and rows from the data database', async () => {
    let { columns, rows } = await exportPacuareRaw()

    assert.ok(columns.includes('id'))
    assert.ok(columns.includes('turtle_species'))
    assert.ok(rows.length >= 2)

    let idIndex = columns.indexOf('id')
    let ids = rows.map((row) => row[idIndex])
    assert.ok(ids.includes('1'))
    assert.ok(ids.includes('2'))
  })
})
