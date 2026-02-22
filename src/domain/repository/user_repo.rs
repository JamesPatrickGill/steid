use crate::domain::email::Email;
use crate::domain::error::DomainError;
use crate::domain::id::UserId;
use crate::domain::user::User;

pub trait UserRepository {
    async fn find_by_id(&self, id: &UserId) -> Result<Option<User>, DomainError>;
    async fn find_by_email(&self, email: &Email) -> Result<Option<User>, DomainError>;
    async fn find_by_username(&self, username: &str) -> Result<Option<User>, DomainError>;
    async fn save(&self, user: User) -> Result<(), DomainError>;
    async fn exists_any(&self) -> Result<bool, DomainError>;
}
