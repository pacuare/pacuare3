use laravel::auth::Auth;
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::home;
use crate::models::{AppAuthorizedUser, AppRole, User};
use crate::services::auth::{dev_auth_enabled, dev_email};

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;
    Ok(redirect!(home::index))
}

/// Signs in as `PACUARE_DEV_EMAIL` without Google. Only available when no
/// Google credentials are configured outside production (see
/// `dev_auth_enabled`) -- it 404s everywhere else.
pub async fn dev_login(auth: Auth<User>) -> laravel::Result<Redirect> {
    laravel::abort_unless(dev_auth_enabled(), 404)?;

    let email = dev_email().to_lowercase();

    if AppAuthorizedUser::find(email.clone()).await?.is_none() {
        create!(AppAuthorizedUser {
            email: &email,
            role: AppRole::Admin,
            added_by: Some("system".to_owned()),
        })
        .await?;
    }

    let user = match User::first_where(User::email.eq(&email)).await? {
        Some(mut user) => {
            laravel::model::update!(user {
                last_login_at: laravel::now()
            })
            .await?;
            user
        }
        None => {
            create!(User {
                name: dev_display_name(&email),
                email: &email,
                email_verified_at: laravel::now(),
                password: None::<laravel::hash::PasswordHash>,
                provider: None::<laravel::auth::social::Provider>,
                provider_id: None::<String>,
                picture_url: None::<String>,
                last_login_at: laravel::now(),
            })
            .await?
        }
    };

    auth.login(&user).await?;
    Ok(redirect!(home::index))
}

fn dev_display_name(email: &str) -> String {
    if email == "aleks@rutins.com" {
        return "Aleks Rutins".to_owned();
    }
    let local = email.split('@').next().unwrap_or(email);
    let words: Vec<String> = local
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() {
        email.to_owned()
    } else {
        words.join(" ")
    }
}
