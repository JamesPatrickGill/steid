use crate::domain::error::DomainError;
use crate::domain::password::PasswordHash;

pub trait PasswordHasher {
    fn hash(&self, raw: &str) -> Result<PasswordHash, DomainError>;
    fn verify(&self, raw: &str, hash: &PasswordHash) -> Result<bool, DomainError>;
}

pub trait GitStorage: Send + Sync {
    fn init_bare(&self, org_name: &str, repo_name: &str) -> Result<(), DomainError>;
}
