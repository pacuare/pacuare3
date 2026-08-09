import { test } from '@japa/runner'

import { exportPacuareRaw } from '../../app/services/data_source.ts'
import { hasTestDataDatabase } from '../helpers.ts'

test.group('exportPacuareRaw', () => {
  test('reads columns and rows from the data database', async ({ assert }) => {
    let { columns, rows } = await exportPacuareRaw()

    assert.include(columns, 'id')
    assert.include(columns, 'turtle_species')
    assert.isAtLeast(rows.length, 2)

    let idIndex = columns.indexOf('id')
    let ids = rows.map((row) => row[idIndex])
    assert.include(ids, '1')
    assert.include(ids, '2')
  }).skip(!hasTestDataDatabase, 'requires DATA_DATABASE_URL')
})
