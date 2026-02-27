mod application;
mod domain;
mod infrastructure;

use application::bootstrap::bootstrap_owner;
use application::config::AppConfig;
use axum_extra::extract::cookie::Key;
use infrastructure::password::Argon2Hasher;
use infrastructure::repository::sqlite::{
    SqliteInviteCodeRepo, SqliteMembershipRepo, SqliteOrgRepo, SqliteRepoRepo, SqliteUserRepo,
};
use infrastructure::web::AppState;

#[tokio::main]
async fn main() {
    let config = AppConfig::load();

    let pool = infrastructure::database::connect(&config.database_url).await;

    let users = SqliteUserRepo::new(pool.clone());
    let orgs = SqliteOrgRepo::new(pool.clone());
    let memberships = SqliteMembershipRepo::new(pool.clone());
    let invites = SqliteInviteCodeRepo::new(pool.clone());
    let repos = SqliteRepoRepo::new(pool);
    let hasher = Argon2Hasher;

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
        repos,
        hasher,
        cookie_key: Key::generate(),
        config: config.clone(),
    };

    let addr: std::net::SocketAddr = config
        .listen_addr
        .parse()
        .expect("invalid STEID_LISTEN_ADDR");
    println!("listening on {addr}");
    infrastructure::web::serve(addr, state).await;
}
