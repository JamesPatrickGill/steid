use crate::domain::email::Email;
use crate::domain::id::UserId;
use crate::domain::password::PasswordHash;

#[derive(Clone)]
pub struct User {
    pub id: UserId,
    pub username: String,
    pub email: Email,
    pub password_hash: PasswordHash,
}

impl User {
    pub fn new(id: UserId, username: String, email: Email, password_hash: PasswordHash) -> Self {
        Self {
            id,
            username,
            email,
            password_hash,
        }
    }
}
