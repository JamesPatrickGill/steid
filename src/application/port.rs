use crate::domain::error::DomainError;
use crate::domain::password::PasswordHash;

pub trait PasswordHasher {
    fn hash(&self, raw: &str) -> Result<PasswordHash, DomainError>;
    fn verify(&self, raw: &str, hash: &PasswordHash) -> Result<bool, DomainError>;
}
