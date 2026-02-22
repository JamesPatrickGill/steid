use crate::domain::id::InviteCodeId;

#[derive(Debug, Clone)]
pub struct InviteCode {
    pub id: InviteCodeId,
    pub code: String,
    pub used: bool,
}

impl InviteCode {
    pub fn new(id: InviteCodeId, code: String) -> Self {
        Self {
            id,
            code,
            used: false,
        }
    }
}
