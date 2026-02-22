use crate::application::config::RegistrationPolicy;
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

pub struct RegisterUserInput {
    pub username: String,
    pub email: String,
    pub password: String,
}

pub async fn register_user(
    policy: &RegistrationPolicy,
    input: RegisterUserInput,
    users: &impl UserRepository,
    orgs: &impl OrgRepository,
    memberships: &impl MembershipRepository,
    hasher: &impl PasswordHasher,
) -> Result<UserId, DomainError> {
    if !policy.allows_registration() {
        return Err(DomainError::RegistrationClosed);
    }

    let email = Email::new(&input.email)?;

    if users.find_by_email(&email).await?.is_some() {
        return Err(DomainError::AlreadyExists("email already taken".into()));
    }
    if users.find_by_username(&input.username).await?.is_some() {
        return Err(DomainError::AlreadyExists("username already taken".into()));
    }

    let password_hash = hasher.hash(&input.password)?;

    let user_id = UserId::new(uuid::Uuid::new_v4().to_string());
    let org_id = OrgId::new(uuid::Uuid::new_v4().to_string());
    let membership_id = MembershipId::new(uuid::Uuid::new_v4().to_string());

    let user = User::new(
        user_id.clone(),
        input.username.clone(),
        email,
        password_hash,
    );
    let org = Organization::new(org_id.clone(), input.username.clone(), input.username);
    let membership = Membership::new(membership_id, user_id.clone(), org_id, Role::Owner);

    users.save(user).await?;
    orgs.save(org).await?;
    memberships.save(membership).await?;

    Ok(user_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::bootstrap::bootstrap_owner;
    use crate::application::config::AppConfig;
    use crate::infrastructure::password::StubHasher;
    use crate::infrastructure::repository::in_memory::{
        InMemoryMembershipRepo, InMemoryOrgRepo, InMemoryUserRepo,
    };

    fn open_policy() -> RegistrationPolicy {
        RegistrationPolicy::Open
    }

    fn make_input(username: &str, email: &str) -> RegisterUserInput {
        RegisterUserInput {
            username: username.into(),
            email: email.into(),
            password: "password123".into(),
        }
    }

    #[tokio::test]
    async fn rejects_when_registration_closed() {
        let policy = RegistrationPolicy::Personal;
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let hasher = StubHasher;

        let err = register_user(
            &policy,
            make_input("alice", "alice@test.com"),
            &users,
            &orgs,
            &memberships,
            &hasher,
        )
        .await
        .unwrap_err();
        assert_eq!(err, DomainError::RegistrationClosed);
    }

    #[tokio::test]
    async fn rejects_duplicate_email() {
        let policy = open_policy();
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let hasher = StubHasher;

        register_user(
            &policy,
            make_input("alice", "alice@test.com"),
            &users,
            &orgs,
            &memberships,
            &hasher,
        )
        .await
        .unwrap();

        let err = register_user(
            &policy,
            make_input("bob", "alice@test.com"),
            &users,
            &orgs,
            &memberships,
            &hasher,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, DomainError::AlreadyExists(_)));
    }

    #[tokio::test]
    async fn rejects_duplicate_username() {
        let policy = open_policy();
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let hasher = StubHasher;

        register_user(
            &policy,
            make_input("alice", "alice@test.com"),
            &users,
            &orgs,
            &memberships,
            &hasher,
        )
        .await
        .unwrap();

        let err = register_user(
            &policy,
            make_input("alice", "other@test.com"),
            &users,
            &orgs,
            &memberships,
            &hasher,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, DomainError::AlreadyExists(_)));
    }

    #[tokio::test]
    async fn success_creates_user_org_membership() {
        let policy = open_policy();
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let hasher = StubHasher;

        let user_id = register_user(
            &policy,
            make_input("alice", "alice@test.com"),
            &users,
            &orgs,
            &memberships,
            &hasher,
        )
        .await
        .unwrap();

        let user = users.find_by_id(&user_id).await.unwrap().unwrap();
        assert_eq!(user.username, "alice");
        assert_eq!(user.email.as_str(), "alice@test.com");

        let org = orgs.find_by_name("alice").await.unwrap().unwrap();
        assert_eq!(org.display_name, "alice");

        let ms = memberships
            .find_by_user_and_org(&user.id, &org.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(ms.role, Role::Owner);
    }

    #[tokio::test]
    async fn rejects_invalid_email() {
        let policy = open_policy();
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let hasher = StubHasher;

        let err = register_user(
            &policy,
            make_input("alice", "not-an-email"),
            &users,
            &orgs,
            &memberships,
            &hasher,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, DomainError::InvalidEmail(_)));
    }

    #[tokio::test]
    async fn works_alongside_bootstrapped_owner() {
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let hasher = StubHasher;

        let config = AppConfig {
            registration: RegistrationPolicy::Open,
            owner_email: "owner@test.com".into(),
            owner_password: "secret".into(),
            owner_username: "owner".into(),
        };
        bootstrap_owner(&config, &users, &orgs, &memberships, &hasher)
            .await
            .unwrap();

        let user_id = register_user(
            &config.registration,
            make_input("alice", "alice@test.com"),
            &users,
            &orgs,
            &memberships,
            &hasher,
        )
        .await
        .unwrap();

        let user = users.find_by_id(&user_id).await.unwrap().unwrap();
        assert_eq!(user.username, "alice");
    }
}
