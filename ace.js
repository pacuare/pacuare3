/**
 * The "ace" entrypoint. Registers tsx's ESM loader (so `bin/console.ts` and
 * everything it imports -- including `#`-subpath imports resolving to `.ts`
 * files and decorated Lucid models -- runs directly from TypeScript source,
 * no build step needed) and then hands off to the real console entrypoint.
 *
 * `node ace build` rewrites this file for production (see
 * @adonisjs/assembler's Bundler#createAceFile) to import the already
 * -compiled `bin/console.js` instead, without tsx in the loop.
 */
import { register } from 'tsx/esm/api'

register()

await import('./bin/console.ts')
