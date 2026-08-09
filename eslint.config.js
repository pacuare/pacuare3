// @ts-check
import js from '@eslint/js'
import tseslint from 'typescript-eslint'

export default tseslint.config(
  {
    ignores: ['build/**', 'node_modules/**', 'tmp/**', 'public/**', 'notebook/**'],
  },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  {
    files: ['**/*.ts'],
    rules: {
      // The codebase uses `let` throughout, even for values that are never reassigned.
      'prefer-const': 'off',
      // The codebase intentionally uses snake_case for raw SQL/DB column names in
      // migrations, and this project doesn't enforce a naming convention, so leave
      // that to reviewers rather than lint.
      '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_' }],
      '@typescript-eslint/no-explicit-any': 'off',
      '@typescript-eslint/no-empty-object-type': 'off',
    },
  },
)
