/**
 * The "ace" entrypoint. Registers @poppinss/ts-exec's ESM loader -- the
 * same TypeScript execution engine @adonisjs/assembler spawns `node ace
 * serve` and `node ace test`'s child processes with (see its
 * `DEFAULT_NODE_ARGS`) -- so `bin/console.ts` and everything it imports,
 * including `#`-subpath imports resolving to `.ts` files and decorated
 * Lucid models, runs directly from TypeScript source, no build step
 * needed. Unlike tsx, it enforces the same strict Node.js module
 * resolution rules (explicit extensions, no directory imports) that
 * `node ace build`'s compiled output has to follow anyway, so nothing
 * works here that wouldn't also work in production.
 *
 * `node ace build` rewrites this file for production (see
 * @adonisjs/assembler's Bundler#createAceFile) to import the already
 * -compiled `bin/console.js` instead, without ts-exec in the loop.
 */
import '@poppinss/ts-exec'

await import('./bin/console.ts')
