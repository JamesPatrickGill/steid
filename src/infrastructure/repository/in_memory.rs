use std::sync::Mutex;

use crate::domain::email::Email;
use crate::domain::error::DomainError;
use crate::domain::id::{OrgId, RepoId, UserId};
use crate::domain::invite::InviteCode;
use crate::domain::membership::Membership;
use crate::domain::org::Organization;
use crate::domain::repo::Repository;
use crate::domain::repository::invite_repo::InviteCodeRepository;
use crate::domain::repository::membership_repo::MembershipRepository;
use crate::domain::repository::org_repo::OrgRepository;
use crate::domain::repository::repo_repo::RepoRepository;
use crate::domain::repository::user_repo::UserRepository;
use crate::domain::user::User;

// --- InMemoryUserRepo ---

pub struct InMemoryUserRepo {
    data: Mutex<Vec<User>>,
}

impl InMemoryUserRepo {
    pub fn new() -> Self {
        Self {
            data: Mutex::new(Vec::new()),
        }
    }
}

impl UserRepository for InMemoryUserRepo {
    async fn find_by_id(&self, id: &UserId) -> Result<Option<User>, DomainError> {
        Ok(self.data.lock().unwrap().iter().find(|u| u.id == *id).cloned())
    }

    async fn find_by_email(&self, email: &Email) -> Result<Option<User>, DomainError> {
        Ok(self.data.lock().unwrap().iter().find(|u| u.email == *email).cloned())
    }

    async fn find_by_username(&self, username: &str) -> Result<Option<User>, DomainError> {
        Ok(self
            .data
            .lock()
            .unwrap()
            .iter()
            .find(|u| u.username == username)
            .cloned())
    }

    async fn save(&self, user: User) -> Result<(), DomainError> {
        self.data.lock().unwrap().push(user);
        Ok(())
    }

    async fn exists_any(&self) -> Result<bool, DomainError> {
        Ok(!self.data.lock().unwrap().is_empty())
    }
}

// --- InMemoryOrgRepo ---

pub struct InMemoryOrgRepo {
    data: Mutex<Vec<Organization>>,
}

impl InMemoryOrgRepo {
    pub fn new() -> Self {
        Self {
            data: Mutex::new(Vec::new()),
        }
    }
}

impl OrgRepository for InMemoryOrgRepo {
    async fn find_by_id(&self, id: &OrgId) -> Result<Option<Organization>, DomainError> {
        Ok(self.data.lock().unwrap().iter().find(|o| o.id == *id).cloned())
    }

    async fn find_by_name(&self, name: &str) -> Result<Option<Organization>, DomainError> {
        Ok(self.data.lock().unwrap().iter().find(|o| o.name == name).cloned())
    }

    async fn save(&self, org: Organization) -> Result<(), DomainError> {
        self.data.lock().unwrap().push(org);
        Ok(())
    }
}

// --- InMemoryMembershipRepo ---

pub struct InMemoryMembershipRepo {
    data: Mutex<Vec<Membership>>,
}

impl InMemoryMembershipRepo {
    pub fn new() -> Self {
        Self {
            data: Mutex::new(Vec::new()),
        }
    }
}

impl MembershipRepository for InMemoryMembershipRepo {
    async fn find_by_user_and_org(
        &self,
        user_id: &UserId,
        org_id: &OrgId,
    ) -> Result<Option<Membership>, DomainError> {
        Ok(self
            .data
            .lock()
            .unwrap()
            .iter()
            .find(|m| m.user_id == *user_id && m.org_id == *org_id)
            .cloned())
    }

    async fn list_by_user(&self, user_id: &UserId) -> Result<Vec<Membership>, DomainError> {
        Ok(self
            .data
            .lock()
            .unwrap()
            .iter()
            .filter(|m| m.user_id == *user_id)
            .cloned()
            .collect())
    }

    async fn list_by_org(&self, org_id: &OrgId) -> Result<Vec<Membership>, DomainError> {
        Ok(self
            .data
            .lock()
            .unwrap()
            .iter()
            .filter(|m| m.org_id == *org_id)
            .cloned()
            .collect())
    }

    async fn save(&self, membership: Membership) -> Result<(), DomainError> {
        self.data.lock().unwrap().push(membership);
        Ok(())
    }
}

// --- InMemoryInviteCodeRepo ---

pub struct InMemoryInviteCodeRepo {
    data: Mutex<Vec<InviteCode>>,
}

impl InMemoryInviteCodeRepo {
    pub fn new() -> Self {
        Self {
            data: Mutex::new(Vec::new()),
        }
    }
}

impl InviteCodeRepository for InMemoryInviteCodeRepo {
    async fn find_by_code(&self, code: &str) -> Result<Option<InviteCode>, DomainError> {
        Ok(self
            .data
            .lock()
            .unwrap()
            .iter()
            .find(|i| i.code == code)
            .cloned())
    }

    async fn save(&self, invite: InviteCode) -> Result<(), DomainError> {
        self.data.lock().unwrap().push(invite);
        Ok(())
    }

    async fn mark_used(&self, code: &str) -> Result<(), DomainError> {
        let mut data = self.data.lock().unwrap();
        if let Some(invite) = data.iter_mut().find(|i| i.code == code) {
            invite.used = true;
        }
        Ok(())
    }

    async fn list_unused(&self) -> Result<Vec<InviteCode>, DomainError> {
        Ok(self
            .data
            .lock()
            .unwrap()
            .iter()
            .filter(|i| !i.used)
            .cloned()
            .collect())
    }
}

// --- InMemoryRepoRepo ---

pub struct InMemoryRepoRepo {
    data: Mutex<Vec<Repository>>,
}

impl InMemoryRepoRepo {
    pub fn new() -> Self {
        Self {
            data: Mutex::new(Vec::new()),
        }
    }
}

impl RepoRepository for InMemoryRepoRepo {
    async fn find_by_id(&self, id: &RepoId) -> Result<Option<Repository>, DomainError> {
        Ok(self.data.lock().unwrap().iter().find(|r| r.id == *id).cloned())
    }

    async fn find_by_org_and_name(
        &self,
        org_id: &OrgId,
        name: &str,
    ) -> Result<Option<Repository>, DomainError> {
        Ok(self
            .data
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.org_id == *org_id && r.name == name)
            .cloned())
    }

    async fn list_by_org(&self, org_id: &OrgId) -> Result<Vec<Repository>, DomainError> {
        Ok(self
            .data
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.org_id == *org_id)
            .cloned()
            .collect())
    }

    async fn save(&self, repo: Repository) -> Result<(), DomainError> {
        self.data.lock().unwrap().push(repo);
        Ok(())
    }
}
