/*
|--------------------------------------------------------------------------
| Edge template globals
|--------------------------------------------------------------------------
*/

import edge from 'edge.js'

/** A user's initials, used by components/avatar.edge as a fallback when they have no Google profile picture. */
edge.global('initials', (name: string): string => {
  let parts = name.trim().split(/\s+/).filter(Boolean)
  if (parts.length === 0) return '?'
  let first = parts[0]?.[0] ?? ''
  let last = parts.length > 1 ? (parts[parts.length - 1]?.[0] ?? '') : ''
  return (first + last).toUpperCase()
})
