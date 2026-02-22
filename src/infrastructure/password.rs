use crate::application::port::PasswordHasher;
use crate::domain::error::DomainError;
use crate::domain::password::PasswordHash;

#[derive(Clone)]
pub struct StubHasher;

impl PasswordHasher for StubHasher {
    fn hash(&self, raw: &str) -> Result<PasswordHash, DomainError> {
        Ok(PasswordHash::new(raw))
    }

    fn verify(&self, raw: &str, hash: &PasswordHash) -> Result<bool, DomainError> {
        Ok(raw == hash.as_str())
    }
}
