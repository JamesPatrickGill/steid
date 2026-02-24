use argon2::Argon2;
use argon2::password_hash::{PasswordHasher as ArgonHasher, PasswordVerifier, SaltString, rand_core::OsRng};

use crate::application::port::PasswordHasher;
use crate::domain::error::DomainError;
use crate::domain::password::PasswordHash;

#[derive(Clone)]
pub struct Argon2Hasher;

impl PasswordHasher for Argon2Hasher {
    fn hash(&self, raw: &str) -> Result<PasswordHash, DomainError> {
        let salt = SaltString::generate(&mut OsRng);
        let hash = Argon2::default()
            .hash_password(raw.as_bytes(), &salt)
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(PasswordHash::new(hash.to_string()))
    }

    fn verify(&self, raw: &str, hash: &PasswordHash) -> Result<bool, DomainError> {
        let parsed = argon2::password_hash::PasswordHash::new(hash.as_str())
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(Argon2::default()
            .verify_password(raw.as_bytes(), &parsed)
            .is_ok())
    }
}

#[cfg(test)]
pub struct StubHasher;

#[cfg(test)]
impl PasswordHasher for StubHasher {
    fn hash(&self, raw: &str) -> Result<PasswordHash, DomainError> {
        Ok(PasswordHash::new(raw))
    }

    fn verify(&self, raw: &str, hash: &PasswordHash) -> Result<bool, DomainError> {
        Ok(raw == hash.as_str())
    }
}
