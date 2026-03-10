mod application;
mod domain;
mod infrastructure;

use application::bootstrap::bootstrap_owner;
use application::config::AppConfig;
use axum_extra::extract::cookie::Key;
use infrastructure::git_storage::DiskGitStorage;
use infrastructure::password::Argon2Hasher;
use infrastructure::repository::sqlite::{
    SqliteInviteCodeRepo, SqliteMembershipRepo, SqliteOrgRepo, SqliteRepoRepo, SqliteUserRepo,
};
use infrastructure::ssh::GitSshServer;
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
    let git_storage = DiskGitStorage::new(&config.data_dir);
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
        git_storage,
        hasher,
        cookie_key: Key::generate(),
        config: config.clone(),
    };

    // Generate or load SSH host key
    let host_key = load_or_generate_host_key(&config.data_dir);

    let http_addr: std::net::SocketAddr = config
        .listen_addr
        .parse()
        .expect("invalid STEID_LISTEN_ADDR");

    let ssh_addr: std::net::SocketAddr = config
        .ssh_addr
        .parse()
        .expect("invalid STEID_SSH_ADDR");

    let ssh_server = GitSshServer::new(&config.data_dir);

    println!("http on {http_addr}");
    println!("ssh  on {ssh_addr}");

    tokio::select! {
        result = infrastructure::web::serve(http_addr, state) => {
            eprintln!("HTTP server exited: {result:?}");
        }
        result = ssh_server.run(ssh_addr, host_key) => {
            eprintln!("SSH server exited: {result:?}");
        }
    }
}

fn load_or_generate_host_key(data_dir: &str) -> russh::keys::PrivateKey {
    let key_path = std::path::Path::new(data_dir).join("ssh_host_key");

    if key_path.exists() {
        let pem = std::fs::read_to_string(&key_path).expect("failed to read SSH host key");
        russh::keys::PrivateKey::from_openssh(&pem).expect("failed to parse SSH host key")
    } else {
        std::fs::create_dir_all(data_dir).expect("failed to create data dir");
        let key = russh::keys::PrivateKey::random(
            &mut rand::thread_rng(),
            russh::keys::Algorithm::Ed25519,
        )
        .expect("failed to generate SSH host key");
        std::fs::write(&key_path, key.to_openssh(russh::keys::ssh_key::LineEnding::LF).unwrap()).expect("failed to write SSH host key");
        println!("generated SSH host key at {}", key_path.display());
        key
    }
}
