use crate::application::config::AppConfig;
use crate::application::port::PasswordHasher;
use crate::domain::email::Email;
use crate::domain::error::DomainError;
use crate::domain::id::{MembershipId, OrgId, UserId};
use crate::domain::membership::{Membership, Role};
use crate::domain::org::Organization;
use crate::domain::repository::membership_repo::MembershipRepository;
use crate::domain::repository::org_repo::OrgRepository;
use crate::domain::repository::user_repo::UserRepository;
use crate::domain::user::User;

pub async fn bootstrap_owner(
    config: &AppConfig,
    users: &impl UserRepository,
    orgs: &impl OrgRepository,
    memberships: &impl MembershipRepository,
    hasher: &impl PasswordHasher,
) -> Result<(), DomainError> {
    if users.exists_any().await? {
        return Ok(());
    }

    let email = Email::new(&config.owner_email)?;
    let password_hash = hasher.hash(&config.owner_password)?;

    let user_id = UserId::new(uuid::Uuid::new_v4().to_string());
    let org_id = OrgId::new(uuid::Uuid::new_v4().to_string());
    let membership_id = MembershipId::new(uuid::Uuid::new_v4().to_string());

    let user = User::new(user_id.clone(), config.owner_username.clone(), email, password_hash);
    let org = Organization::new(
        org_id.clone(),
        config.owner_username.clone(),
        config.owner_username.clone(),
    );
    let membership = Membership::new(membership_id, user_id, org_id, Role::Owner);

    users.save(user).await?;
    orgs.save(org).await?;
    memberships.save(membership).await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::config::RegistrationPolicy;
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

    #[tokio::test]
    async fn creates_owner_user_org_and_membership() {
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let hasher = StubHasher;

        bootstrap_owner(&test_config(), &users, &orgs, &memberships, &hasher)
            .await
            .unwrap();

        let user = users.find_by_username("owner").await.unwrap().unwrap();
        assert_eq!(user.email.as_str(), "owner@test.com");

        let org = orgs.find_by_name("owner").await.unwrap().unwrap();
        assert_eq!(org.display_name, "owner");

        let ms = memberships
            .find_by_user_and_org(&user.id, &org.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(ms.role, Role::Owner);
    }

    #[tokio::test]
    async fn idempotent_skips_if_users_exist() {
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let hasher = StubHasher;
        let config = test_config();

        bootstrap_owner(&config, &users, &orgs, &memberships, &hasher)
            .await
            .unwrap();
        bootstrap_owner(&config, &users, &orgs, &memberships, &hasher)
            .await
            .unwrap();

        assert!(users.exists_any().await.unwrap());
    }

    #[tokio::test]
    async fn rejects_invalid_email() {
        let config = AppConfig {
            owner_email: "not-an-email".into(),
            ..test_config()
        };
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let hasher = StubHasher;

        let err = bootstrap_owner(&config, &users, &orgs, &memberships, &hasher)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::InvalidEmail(_)));
    }
}
