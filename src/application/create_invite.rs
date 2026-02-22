use crate::domain::error::DomainError;
use crate::domain::id::InviteCodeId;
use crate::domain::invite::InviteCode;
use crate::domain::repository::invite_repo::InviteCodeRepository;

pub async fn create_invite(
    invites: &impl InviteCodeRepository,
) -> Result<String, DomainError> {
    let id = InviteCodeId::new(uuid::Uuid::new_v4().to_string());
    let code = uuid::Uuid::new_v4().to_string().replace("-", "")[..8].to_string();
    let invite = InviteCode::new(id, code.clone());
    invites.save(invite).await?;
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::repository::in_memory::InMemoryInviteCodeRepo;

    #[tokio::test]
    async fn creates_unused_invite() {
        let invites = InMemoryInviteCodeRepo::new();
        let code = create_invite(&invites).await.unwrap();
        assert_eq!(code.len(), 8);

        let invite = invites.find_by_code(&code).await.unwrap().unwrap();
        assert!(!invite.used);
    }

    #[tokio::test]
    async fn creates_unique_codes() {
        let invites = InMemoryInviteCodeRepo::new();
        let code1 = create_invite(&invites).await.unwrap();
        let code2 = create_invite(&invites).await.unwrap();
        assert_ne!(code1, code2);
    }
}
