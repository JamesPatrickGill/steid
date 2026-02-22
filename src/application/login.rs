use crate::application::port::PasswordHasher;
use crate::domain::error::DomainError;
use crate::domain::id::UserId;
use crate::domain::repository::user_repo::UserRepository;

pub struct LoginInput {
    pub username: String,
    pub password: String,
}

pub async fn login(
    input: LoginInput,
    users: &impl UserRepository,
    hasher: &impl PasswordHasher,
) -> Result<UserId, DomainError> {
    let user = users
        .find_by_username(&input.username)
        .await?
        .ok_or(DomainError::Unauthorized)?;

    if !hasher.verify(&input.password, &user.password_hash)? {
        return Err(DomainError::Unauthorized);
    }

    Ok(user.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::bootstrap::bootstrap_owner;
    use crate::application::config::{AppConfig, RegistrationPolicy};
    use crate::infrastructure::password::StubHasher;
    use crate::infrastructure::repository::in_memory::{
        InMemoryMembershipRepo, InMemoryOrgRepo, InMemoryUserRepo,
    };

    fn test_config() -> AppConfig {
        AppConfig {
            registration: RegistrationPolicy::Personal,
            owner_email: "owner@test.com".into(),
            owner_password: "secret".into(),
            owner_username: "owner".into(),
        }
    }

    async fn setup() -> (InMemoryUserRepo, InMemoryOrgRepo, InMemoryMembershipRepo, StubHasher) {
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let hasher = StubHasher;
        bootstrap_owner(&test_config(), &users, &orgs, &memberships, &hasher)
            .await
            .unwrap();
        (users, orgs, memberships, hasher)
    }

    #[tokio::test]
    async fn login_success() {
        let (users, _, _, hasher) = setup().await;

        let result = login(
            LoginInput {
                username: "owner".into(),
                password: "secret".into(),
            },
            &users,
            &hasher,
        )
        .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn login_wrong_password() {
        let (users, _, _, hasher) = setup().await;

        let err = login(
            LoginInput {
                username: "owner".into(),
                password: "wrong".into(),
            },
            &users,
            &hasher,
        )
        .await
        .unwrap_err();

        assert_eq!(err, DomainError::Unauthorized);
    }

    #[tokio::test]
    async fn login_unknown_user() {
        let (users, _, _, hasher) = setup().await;

        let err = login(
            LoginInput {
                username: "nobody".into(),
                password: "secret".into(),
            },
            &users,
            &hasher,
        )
        .await
        .unwrap_err();

        assert_eq!(err, DomainError::Unauthorized);
    }
}
