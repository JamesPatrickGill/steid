use crate::domain::error::DomainError;
use crate::domain::invite::InviteCode;

pub trait InviteCodeRepository {
    async fn find_by_code(&self, code: &str) -> Result<Option<InviteCode>, DomainError>;
    async fn save(&self, invite: InviteCode) -> Result<(), DomainError>;
    async fn mark_used(&self, code: &str) -> Result<(), DomainError>;
    async fn list_unused(&self) -> Result<Vec<InviteCode>, DomainError>;
}
