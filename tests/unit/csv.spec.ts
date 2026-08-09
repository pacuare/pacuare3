import { test } from '@japa/runner'

import { toCsv } from '../../app/services/csv.ts'

test.group('toCsv', () => {
  test('encodes a header row plus data rows', ({ assert }) => {
    let csv = toCsv(
      ['id', 'name'],
      [
        [1, 'Alice'],
        [2, 'Bob'],
      ],
    )

    assert.equal(csv, 'id,name\n1,Alice\n2,Bob\n')
  })

  test('quotes fields containing commas, quotes, or newlines', ({ assert }) => {
    let csv = toCsv(['note'], [['has, a comma'], ['has "quotes"'], ['has\na newline']])

    assert.equal(csv, 'note\n"has, a comma"\n"has ""quotes"""\n"has\na newline"\n')
  })

  test('renders null and undefined as empty fields', ({ assert }) => {
    let csv = toCsv(['a', 'b'], [[null, undefined]])

    assert.equal(csv, 'a,b\n,\n')
  })
})
