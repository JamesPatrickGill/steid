#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RegistrationPolicy {
    Personal,
    Invite,
    Open,
}

impl RegistrationPolicy {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "invite" => Self::Invite,
            "open" => Self::Open,
            _ => Self::Personal,
        }
    }

    pub fn allows_registration(&self) -> bool {
        matches!(self, Self::Invite | Self::Open)
    }

    pub fn allows_invites(&self) -> bool {
        matches!(self, Self::Invite)
    }
}

fn default_registration() -> RegistrationPolicy {
    RegistrationPolicy::Personal
}

fn default_owner_email() -> String {
    "admin@localhost.dev".into()
}

fn default_owner_password() -> String {
    "changeme".into()
}

fn default_owner_username() -> String {
    "admin".into()
}

fn default_database_url() -> String {
    "sqlite:steid.db?mode=rwc".into()
}

fn default_listen_addr() -> String {
    "127.0.0.1:3000".into()
}

fn default_data_dir() -> String {
    "./data".into()
}

fn default_ssh_addr() -> String {
    "127.0.0.1:2222".into()
}

#[derive(Clone, serde::Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_registration")]
    pub registration: RegistrationPolicy,
    #[serde(default = "default_owner_email")]
    pub owner_email: String,
    #[serde(default = "default_owner_password")]
    pub owner_password: String,
    #[serde(default = "default_owner_username")]
    pub owner_username: String,
    #[serde(default = "default_database_url")]
    pub database_url: String,
    #[serde(default = "default_listen_addr")]
    pub listen_addr: String,
    #[serde(default = "default_data_dir")]
    pub data_dir: String,
    #[serde(default = "default_ssh_addr")]
    pub ssh_addr: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            registration: default_registration(),
            owner_email: default_owner_email(),
            owner_password: default_owner_password(),
            owner_username: default_owner_username(),
            database_url: default_database_url(),
            listen_addr: default_listen_addr(),
            data_dir: default_data_dir(),
            ssh_addr: default_ssh_addr(),
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let env = std::env::var("STEID_ENV").unwrap_or_else(|_| "dev".into());
        let _ = dotenvy::from_filename(format!(".env.{env}"));
        envy::prefixed("STEID_")
            .from_env::<AppConfig>()
            .expect("failed to parse config from environment")
    }
}
