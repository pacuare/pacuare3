import env from '#start/env'

export const dockerConfig = {
  socketPath: env.get('DOCKER_SOCKET_PATH', '/var/run/docker.sock'),
  apiVersion: env.get('DOCKER_API_VERSION', 'v1.41'),
  network: env.get('DOCKER_NETWORK', 'pacuare-spaces'),
  // Image every space's container runs, built from ./notebook. Re-pulled by
  // the settings page's "Update" action.
  notebookImage: env.get('NOTEBOOK_IMAGE', 'quay.io/aspr/pacuare3-notebook:latest'),
  // Credentials for pulling `notebookImage`, only needed if it lives in a
  // private registry. `registryServer` defaults to the host parsed out of
  // `notebookImage` itself (see `registryHostFor` in ./provision.ts).
  registryUsername: env.get('DOCKER_REGISTRY_USERNAME', ''),
  registryPassword: env.get('DOCKER_REGISTRY_PASSWORD', ''),
  registryServer: env.get('DOCKER_REGISTRY_SERVER', ''),
}
