use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::http::handlers::home;
use crate::models::{AppAuthorizedUser, User};

pub async fn redirect(Params(provider): Params<Provider>) -> laravel::Result<Redirect> {
    social::redirect(provider)
}

pub async fn callback(Params(provider): Params<Provider>, auth: Auth<User>) -> laravel::Result<Redirect> {
    // The user backed out of the Google consent screen -- not an error,
    // just send them back to the signed-out home page.
    let profile = match social::user(provider).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => return Ok(redirect!(home::index)),
        Err(_) => return Ok(Redirect::to("/?error=google_error")),
    };

    let Some(email) = profile.verified_email() else {
        return Ok(Redirect::to("/?error=google_no_email"));
    };
    let email = email.to_lowercase();

    if AppAuthorizedUser::find(email.clone()).await?.is_none() {
        return Ok(Redirect::to("/?error=not_authorized"));
    }

    let user = find_or_create_user(&profile, &email).await?;
    auth.login(&user).await?;

    Ok(redirect!(home::index))
}

async fn find_or_create_user(profile: &social::User, email: &str) -> laravel::Result<User> {
    let now = laravel::now();
    let name = profile.name.clone().unwrap_or_else(|| email.to_owned());

    if let Some(mut user) =
        User::first_where(User::provider.eq(&profile.provider) & User::provider_id.eq(&profile.id)).await?
    {
        update!(user {
            name: &name,
            picture_url: profile.avatar.clone(),
            last_login_at: now,
        })
        .await?;
        return Ok(user);
    }

    if let Some(mut user) = User::first_where(User::email.eq(email)).await? {
        let provider = user.provider.clone().unwrap_or_else(|| profile.provider.clone());
        let provider_id = user.provider_id.clone().unwrap_or_else(|| profile.id.clone());
        update!(user {
            name: &name,
            email_verified_at: now.clone(),
            provider,
            provider_id,
            picture_url: profile.avatar.clone(),
            last_login_at: now,
        })
        .await?;
        return Ok(user);
    }

    create!(User {
        name: &name,
        email,
        email_verified_at: now.clone(),
        password: None::<laravel::hash::PasswordHash>,
        provider: profile.provider.clone(),
        provider_id: profile.id.clone(),
        picture_url: profile.avatar.clone(),
        last_login_at: now,
    })
    .await
}
