use crate::domain::id::{OrgId, RepoId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Public,
    Private,
}

#[derive(Debug, Clone)]
pub struct Repository {
    pub id: RepoId,
    pub org_id: OrgId,
    pub name: String,
    pub description: String,
    pub visibility: Visibility,
}

impl Repository {
    pub fn new(
        id: RepoId,
        org_id: OrgId,
        name: String,
        description: String,
        visibility: Visibility,
    ) -> Self {
        Self {
            id,
            org_id,
            name,
            description,
            visibility,
        }
    }
}
