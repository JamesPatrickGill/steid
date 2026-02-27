use crate::domain::email::Email;
use crate::domain::id::{OrgId, UserId};
use crate::domain::password::PasswordHash;

#[derive(Clone)]
pub struct User {
    pub id: UserId,
    pub username: String,
    pub email: Email,
    pub password_hash: PasswordHash,
    pub personal_org_id: OrgId,
}

impl User {
    pub fn new(
        id: UserId,
        username: String,
        email: Email,
        password_hash: PasswordHash,
        personal_org_id: OrgId,
    ) -> Self {
        Self {
            id,
            username,
            email,
            password_hash,
            personal_org_id,
        }
    }
}
