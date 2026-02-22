use crate::domain::id::OrgId;

#[derive(Debug, Clone)]
pub struct Organization {
    pub id: OrgId,
    pub name: String,
    pub display_name: String,
}

impl Organization {
    pub fn new(id: OrgId, name: String, display_name: String) -> Self {
        Self {
            id,
            name,
            display_name,
        }
    }
}
