use crate::application::config::RegistrationPolicy;
use crate::application::port::PasswordHasher;
use crate::domain::email::Email;
use crate::domain::error::DomainError;
use crate::domain::id::{MembershipId, OrgId, UserId};
use crate::domain::membership::{Membership, Role};
use crate::domain::org::Organization;
use crate::domain::repository::invite_repo::InviteCodeRepository;
use crate::domain::repository::membership_repo::MembershipRepository;
use crate::domain::repository::org_repo::OrgRepository;
use crate::domain::repository::user_repo::UserRepository;
use crate::domain::user::User;

pub struct RegisterUserInput {
    pub username: String,
    pub email: String,
    pub password: String,
    pub invite_code: Option<String>,
}

pub async fn register_user(
    policy: &RegistrationPolicy,
    input: RegisterUserInput,
    users: &impl UserRepository,
    orgs: &impl OrgRepository,
    memberships: &impl MembershipRepository,
    invites: &impl InviteCodeRepository,
    hasher: &impl PasswordHasher,
) -> Result<UserId, DomainError> {
    if !policy.allows_registration() {
        return Err(DomainError::RegistrationClosed);
    }

    if *policy == RegistrationPolicy::Invite {
        let code = input.invite_code.as_deref().ok_or(DomainError::InvalidInviteCode)?;
        let invite = invites
            .find_by_code(code)
            .await?
            .ok_or(DomainError::InvalidInviteCode)?;
        if invite.used {
            return Err(DomainError::InvalidInviteCode);
        }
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
        org_id.clone(),
    );
    let org = Organization::new(org_id.clone(), input.username.clone(), input.username);
    let membership = Membership::new(membership_id, user_id.clone(), org_id, Role::Owner);

    orgs.save(org).await?;
    users.save(user).await?;
    memberships.save(membership).await?;

    if *policy == RegistrationPolicy::Invite {
        invites.mark_used(input.invite_code.as_deref().unwrap()).await?;
    }

    Ok(user_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::bootstrap::bootstrap_owner;
    use crate::application::config::AppConfig;
    use crate::application::create_invite::create_invite;
    use crate::infrastructure::password::StubHasher;
    use crate::infrastructure::repository::in_memory::{
        InMemoryInviteCodeRepo, InMemoryMembershipRepo, InMemoryOrgRepo, InMemoryUserRepo,
    };

    fn open_policy() -> RegistrationPolicy {
        RegistrationPolicy::Open
    }

    fn make_input(username: &str, email: &str) -> RegisterUserInput {
        RegisterUserInput {
            username: username.into(),
            email: email.into(),
            password: "password123".into(),
            invite_code: None,
        }
    }

    fn make_input_with_code(username: &str, email: &str, code: &str) -> RegisterUserInput {
        RegisterUserInput {
            username: username.into(),
            email: email.into(),
            password: "password123".into(),
            invite_code: Some(code.into()),
        }
    }

    #[tokio::test]
    async fn rejects_when_registration_closed() {
        let policy = RegistrationPolicy::Personal;
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let invites = InMemoryInviteCodeRepo::new();
        let hasher = StubHasher;

        let err = register_user(
            &policy,
            make_input("alice", "alice@test.com"),
            &users,
            &orgs,
            &memberships,
            &invites,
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
        let invites = InMemoryInviteCodeRepo::new();
        let hasher = StubHasher;

        register_user(
            &policy,
            make_input("alice", "alice@test.com"),
            &users,
            &orgs,
            &memberships,
            &invites,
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
            &invites,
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
        let invites = InMemoryInviteCodeRepo::new();
        let hasher = StubHasher;

        register_user(
            &policy,
            make_input("alice", "alice@test.com"),
            &users,
            &orgs,
            &memberships,
            &invites,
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
            &invites,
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
        let invites = InMemoryInviteCodeRepo::new();
        let hasher = StubHasher;

        let user_id = register_user(
            &policy,
            make_input("alice", "alice@test.com"),
            &users,
            &orgs,
            &memberships,
            &invites,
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
        let invites = InMemoryInviteCodeRepo::new();
        let hasher = StubHasher;

        let err = register_user(
            &policy,
            make_input("alice", "not-an-email"),
            &users,
            &orgs,
            &memberships,
            &invites,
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
        let invites = InMemoryInviteCodeRepo::new();
        let hasher = StubHasher;

        let config = AppConfig {
            registration: RegistrationPolicy::Open,
            owner_email: "owner@test.com".into(),
            owner_password: "secret".into(),
            owner_username: "owner".into(),
            ..AppConfig::default()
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
            &invites,
            &hasher,
        )
        .await
        .unwrap();

        let user = users.find_by_id(&user_id).await.unwrap().unwrap();
        assert_eq!(user.username, "alice");
    }

    // --- Invite policy tests ---

    #[tokio::test]
    async fn invite_policy_rejects_without_code() {
        let policy = RegistrationPolicy::Invite;
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let invites = InMemoryInviteCodeRepo::new();
        let hasher = StubHasher;

        let err = register_user(
            &policy,
            make_input("alice", "alice@test.com"),
            &users,
            &orgs,
            &memberships,
            &invites,
            &hasher,
        )
        .await
        .unwrap_err();
        assert_eq!(err, DomainError::InvalidInviteCode);
    }

    #[tokio::test]
    async fn invite_policy_rejects_bad_code() {
        let policy = RegistrationPolicy::Invite;
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let invites = InMemoryInviteCodeRepo::new();
        let hasher = StubHasher;

        let err = register_user(
            &policy,
            make_input_with_code("alice", "alice@test.com", "badcode1"),
            &users,
            &orgs,
            &memberships,
            &invites,
            &hasher,
        )
        .await
        .unwrap_err();
        assert_eq!(err, DomainError::InvalidInviteCode);
    }

    #[tokio::test]
    async fn invite_policy_accepts_valid_code() {
        let policy = RegistrationPolicy::Invite;
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let invites = InMemoryInviteCodeRepo::new();
        let hasher = StubHasher;

        let code = create_invite(&invites).await.unwrap();

        let user_id = register_user(
            &policy,
            make_input_with_code("alice", "alice@test.com", &code),
            &users,
            &orgs,
            &memberships,
            &invites,
            &hasher,
        )
        .await
        .unwrap();

        let user = users.find_by_id(&user_id).await.unwrap().unwrap();
        assert_eq!(user.username, "alice");

        // Code should be marked as used
        let invite = invites.find_by_code(&code).await.unwrap().unwrap();
        assert!(invite.used);
    }

    #[tokio::test]
    async fn invite_policy_rejects_reused_code() {
        let policy = RegistrationPolicy::Invite;
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let invites = InMemoryInviteCodeRepo::new();
        let hasher = StubHasher;

        let code = create_invite(&invites).await.unwrap();

        register_user(
            &policy,
            make_input_with_code("alice", "alice@test.com", &code),
            &users,
            &orgs,
            &memberships,
            &invites,
            &hasher,
        )
        .await
        .unwrap();

        let err = register_user(
            &policy,
            make_input_with_code("bob", "bob@test.com", &code),
            &users,
            &orgs,
            &memberships,
            &invites,
            &hasher,
        )
        .await
        .unwrap_err();
        assert_eq!(err, DomainError::InvalidInviteCode);
    }

    #[tokio::test]
    async fn open_policy_ignores_invite_code() {
        let policy = open_policy();
        let users = InMemoryUserRepo::new();
        let orgs = InMemoryOrgRepo::new();
        let memberships = InMemoryMembershipRepo::new();
        let invites = InMemoryInviteCodeRepo::new();
        let hasher = StubHasher;

        // Should work fine with a random invite_code that doesn't exist
        let user_id = register_user(
            &policy,
            make_input_with_code("alice", "alice@test.com", "whatever"),
            &users,
            &orgs,
            &memberships,
            &invites,
            &hasher,
        )
        .await
        .unwrap();

        let user = users.find_by_id(&user_id).await.unwrap().unwrap();
        assert_eq!(user.username, "alice");
    }
}
