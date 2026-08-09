/**
 * Pulls in the `HttpContext` augmentations (`ctx.ally`, `ctx.view`) that
 * `@adonisjs/ally` and `@adonisjs/core`'s Edge provider declare in their own
 * provider modules. Those modules are only ever referenced by string inside
 * adonisrc.ts's `providers` array at runtime, so TypeScript never sees them
 * on its own -- this file's only job is to make sure it does.
 */
import type {} from '@adonisjs/ally/ally_provider'
import type {} from '@adonisjs/core/providers/edge_provider'
