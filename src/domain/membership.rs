use crate::domain::id::{MembershipId, OrgId, UserId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Owner,
    Member,
}

#[derive(Debug, Clone)]
pub struct Membership {
    pub id: MembershipId,
    pub user_id: UserId,
    pub org_id: OrgId,
    pub role: Role,
}

impl Membership {
    pub fn new(id: MembershipId, user_id: UserId, org_id: OrgId, role: Role) -> Self {
        Self {
            id,
            user_id,
            org_id,
            role,
        }
    }
}
