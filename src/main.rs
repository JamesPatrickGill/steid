mod application;
mod domain;
mod infrastructure;

use std::net::SocketAddr;

use application::bootstrap::bootstrap_owner;
use application::config::{AppConfig, RegistrationPolicy};
use axum_extra::extract::cookie::Key;
use infrastructure::password::StubHasher;
use infrastructure::repository::sqlite::{
    SqliteInviteCodeRepo, SqliteMembershipRepo, SqliteOrgRepo, SqliteUserRepo,
};
use infrastructure::web::AppState;

#[tokio::main]
async fn main() {
    let config = AppConfig {
        registration: RegistrationPolicy::from_str(
            &std::env::var("STEID_REGISTRATION").unwrap_or_default(),
        ),
        owner_email: std::env::var("STEID_OWNER_EMAIL")
            .unwrap_or_else(|_| "admin@localhost.dev".into()),
        owner_password: std::env::var("STEID_OWNER_PASSWORD")
            .unwrap_or_else(|_| "changeme".into()),
        owner_username: std::env::var("STEID_OWNER_USERNAME")
            .unwrap_or_else(|_| "admin".into()),
    };

    let pool = infrastructure::database::connect("sqlite:steid.db?mode=rwc").await;

    let users = SqliteUserRepo::new(pool.clone());
    let orgs = SqliteOrgRepo::new(pool.clone());
    let memberships = SqliteMembershipRepo::new(pool.clone());
    let invites = SqliteInviteCodeRepo::new(pool);
    let hasher = StubHasher;

    bootstrap_owner(&config, &users, &orgs, &memberships, &hasher)
        .await
        .expect("failed to bootstrap owner");

    println!(
        "owner '{}' bootstrapped (policy: {:?})",
        config.owner_username, config.registration
    );

    let state = AppState {
        users,
        orgs,
        memberships,
        invites,
        hasher,
        cookie_key: Key::generate(),
        config: config.clone(),
    };

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("listening on {addr}");
    infrastructure::web::serve(addr, state).await;
}
