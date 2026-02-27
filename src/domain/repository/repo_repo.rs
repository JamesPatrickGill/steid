use crate::domain::error::DomainError;
use crate::domain::id::{OrgId, RepoId};
use crate::domain::repo::Repository;

pub trait RepoRepository {
    async fn find_by_id(&self, id: &RepoId) -> Result<Option<Repository>, DomainError>;
    async fn find_by_org_and_name(
        &self,
        org_id: &OrgId,
        name: &str,
    ) -> Result<Option<Repository>, DomainError>;
    async fn list_by_org(&self, org_id: &OrgId) -> Result<Vec<Repository>, DomainError>;
    async fn save(&self, repo: Repository) -> Result<(), DomainError>;
}
