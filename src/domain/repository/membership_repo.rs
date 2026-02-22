use crate::domain::error::DomainError;
use crate::domain::id::{OrgId, UserId};
use crate::domain::membership::Membership;

pub trait MembershipRepository {
    fn find_by_user_and_org(
        &self,
        user_id: &UserId,
        org_id: &OrgId,
    ) -> Result<Option<Membership>, DomainError>;
    fn list_by_user(&self, user_id: &UserId) -> Result<Vec<Membership>, DomainError>;
    fn list_by_org(&self, org_id: &OrgId) -> Result<Vec<Membership>, DomainError>;
    fn save(&self, membership: Membership) -> Result<(), DomainError>;
}
