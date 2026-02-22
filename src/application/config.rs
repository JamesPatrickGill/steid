#[derive(Debug, Clone, PartialEq, Eq)]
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
}

#[derive(Clone)]
pub struct AppConfig {
    pub registration: RegistrationPolicy,
    pub owner_email: String,
    pub owner_password: String,
    pub owner_username: String,
}
