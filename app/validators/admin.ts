import vine from '@vinejs/vine'

export const addUserValidator = vine.compile(
  vine.object({
    email: vine.string().trim().email(),
    role: vine.enum(['admin', 'member'] as const),
  }),
)

export const roleValidator = vine.compile(
  vine.object({
    role: vine.enum(['admin', 'member'] as const),
  }),
)
