use laravel::config::Section;

/// Pacuare3 application settings, each read from the environment variable it
/// names. Everything is optional here so the app boots with zero
/// infrastructure (for example in tests); the fallbacks live at the call
/// sites that need a concrete value.
#[derive(Debug, Clone, Section)]
pub struct Pacuare {
    /// Google OAuth2 client, from https://console.cloud.google.com/apis/credentials
    #[env("GOOGLE_CLIENT_ID")]
    pub google_client_id: Option<String>,
    #[env("GOOGLE_CLIENT_SECRET")]
    pub google_client_secret: Option<String>,

    /// Docker daemon this app provisions per-user spaces against.
    #[env("DOCKER_SOCKET_PATH")]
    pub docker_socket_path: Option<String>,
    #[env("DOCKER_API_VERSION")]
    pub docker_api_version: Option<String>,
    /// Bridge network every space's container is attached to.
    #[env("DOCKER_NETWORK")]
    pub docker_network: Option<String>,
    /// Image every space's container runs, built from `./notebook`.
    #[env("NOTEBOOK_IMAGE")]
    pub notebook_image: Option<String>,
    /// Whether provisioning pulls the notebook image before creating a
    /// space. `"true"`/`"false"`.
    #[env("PULL_NOTEBOOK")]
    pub pull_notebook: Option<String>,

    /// Only needed if `NOTEBOOK_IMAGE` lives in a private registry.
    #[env("DOCKER_REGISTRY_USERNAME")]
    pub docker_registry_username: Option<String>,
    #[env("DOCKER_REGISTRY_PASSWORD")]
    pub docker_registry_password: Option<String>,
    #[env("DOCKER_REGISTRY_SERVER")]
    pub docker_registry_server: Option<String>,

    /// The authorized user the local dev sign-in acts as. Only used when no
    /// Google credentials are configured outside production.
    #[env("PACUARE_DEV_EMAIL")]
    pub dev_email: Option<String>,
    /// Set to `"true"` to enable the dev sign-in even outside local/testing
    /// environments. Never enable this in production.
    #[env("PACUARE_DEV_AUTH")]
    pub dev_auth: Option<String>,

    /// Comma-separated emails allowed into the data-admin interface on the
    /// admin subdomain. Empty means nobody.
    #[env("PACUARE_DATA_ADMINS")]
    pub data_admins: Option<String>,
    /// Host the data-admin interface is routed on.
    #[env("PACUARE_ADMIN_HOST")]
    pub admin_host: Option<String>,
}

impl Pacuare {
    /// Whether the Google sign-in button should be offered: only when a
    /// Google OAuth client is configured.
    pub fn google_configured(&self) -> bool {
        self.google_client_id.as_deref().is_some_and(|id| !id.trim().is_empty())
            && self
                .google_client_secret
                .as_deref()
                .is_some_and(|secret| !secret.trim().is_empty())
    }
}
