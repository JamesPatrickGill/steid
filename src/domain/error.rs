#[derive(Debug, PartialEq, Eq)]
pub enum DomainError {
    InvalidEmail(String),
    NotFound(String),
    AlreadyExists(String),
    Unauthorized,
    RegistrationClosed,
    InvalidInviteCode,
    Internal(String),
}

impl std::fmt::Display for DomainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidEmail(msg) => write!(f, "invalid email: {msg}"),
            Self::NotFound(msg) => write!(f, "not found: {msg}"),
            Self::AlreadyExists(msg) => write!(f, "already exists: {msg}"),
            Self::Unauthorized => write!(f, "unauthorized"),
            Self::RegistrationClosed => write!(f, "registration is closed"),
            Self::InvalidInviteCode => write!(f, "invalid or used invite code"),
            Self::Internal(msg) => write!(f, "internal error: {msg}"),
        }
    }
}

impl std::error::Error for DomainError {}
