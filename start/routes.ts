/*
|--------------------------------------------------------------------------
| Routes file
|--------------------------------------------------------------------------
|
| `/notebook/app/*` (the embedded marimo iframe) is deliberately NOT
| defined here -- see bin/server.ts and app/services/notebook_proxy.ts.
|
*/

import router from '@adonisjs/core/services/router'

import { middleware } from '#start/kernel'

const HomeController = () => import('#controllers/home_controller')
const AuthController = () => import('#controllers/auth_controller')
const GoogleController = () => import('#controllers/auth/google_controller')
const NotebookController = () => import('#controllers/notebook_controller')
const SettingsController = () => import('#controllers/settings_controller')
const AdminController = () => import('#controllers/admin_controller')

router.get('/', [HomeController, 'index'])

router
  .group(() => {
    router.get('/google', [GoogleController, 'redirect'])
    router.get('/google/callback', [GoogleController, 'callback'])
    router.post('/logout', [AuthController, 'logout'])
  })
  .prefix('/auth')

router
  .group(() => {
    router.post('/provision', [NotebookController, 'provision'])
    router.post('/reset', [NotebookController, 'reset'])
    router.post('/update', [NotebookController, 'update'])
    router.post('/destroy', [NotebookController, 'destroy'])
  })
  .prefix('/notebook')
  .use(middleware.requireAuth())

router.get('/settings', [SettingsController, 'index']).use(middleware.requireAuth())

router
  .group(() => {
    router.post('/users', [AdminController, 'addUser'])
    router.post('/users/:email/role', [AdminController, 'setRole'])
    router.post('/users/:email/remove', [AdminController, 'removeUser'])
  })
  .prefix('/admin')
  .use([middleware.requireAuth(), middleware.requireAdmin()])
