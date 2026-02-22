use crate::domain::error::DomainError;
use crate::domain::id::OrgId;
use crate::domain::org::Organization;

pub trait OrgRepository {
    async fn find_by_id(&self, id: &OrgId) -> Result<Option<Organization>, DomainError>;
    async fn find_by_name(&self, name: &str) -> Result<Option<Organization>, DomainError>;
    async fn save(&self, org: Organization) -> Result<(), DomainError>;
}
