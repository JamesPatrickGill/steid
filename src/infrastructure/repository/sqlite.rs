use sqlx::{Row, SqlitePool};

use crate::domain::email::Email;
use crate::domain::error::DomainError;
use crate::domain::id::{InviteCodeId, MembershipId, OrgId, RepoId, UserId};
use crate::domain::invite::InviteCode;
use crate::domain::membership::{Membership, Role};
use crate::domain::org::Organization;
use crate::domain::password::PasswordHash;
use crate::domain::repo::{Repository, Visibility};
use crate::domain::repository::invite_repo::InviteCodeRepository;
use crate::domain::repository::membership_repo::MembershipRepository;
use crate::domain::repository::org_repo::OrgRepository;
use crate::domain::repository::repo_repo::RepoRepository;
use crate::domain::repository::user_repo::UserRepository;
use crate::domain::user::User;

fn to_internal(e: sqlx::Error) -> DomainError {
    DomainError::Internal(e.to_string())
}

fn row_to_user(row: &sqlx::sqlite::SqliteRow) -> Result<User, DomainError> {
    let id: String = row.get("id");
    let username: String = row.get("username");
    let email_str: String = row.get("email");
    let password_hash: String = row.get("password_hash");
    let personal_org_id: String = row.get("personal_org_id");
    let email = Email::new(&email_str)?;
    Ok(User::new(
        UserId::new(id),
        username,
        email,
        PasswordHash::new(password_hash),
        OrgId::new(personal_org_id),
    ))
}

fn row_to_org(row: &sqlx::sqlite::SqliteRow) -> Organization {
    let id: String = row.get("id");
    let name: String = row.get("name");
    let display_name: String = row.get("display_name");
    Organization::new(OrgId::new(id), name, display_name)
}

fn role_to_str(role: &Role) -> &'static str {
    match role {
        Role::Owner => "owner",
        Role::Member => "member",
    }
}

fn str_to_role(s: &str) -> Role {
    match s {
        "owner" => Role::Owner,
        _ => Role::Member,
    }
}

fn row_to_membership(row: &sqlx::sqlite::SqliteRow) -> Membership {
    let id: String = row.get("id");
    let user_id: String = row.get("user_id");
    let org_id: String = row.get("org_id");
    let role: String = row.get("role");
    Membership::new(
        MembershipId::new(id),
        UserId::new(user_id),
        OrgId::new(org_id),
        str_to_role(&role),
    )
}

// --- SqliteUserRepo ---

#[derive(Clone)]
pub struct SqliteUserRepo {
    pool: SqlitePool,
}

impl SqliteUserRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl UserRepository for SqliteUserRepo {
    async fn find_by_id(&self, id: &UserId) -> Result<Option<User>, DomainError> {
        let row = sqlx::query("SELECT id, username, email, password_hash, personal_org_id FROM users WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(to_internal)?;
        row.map(|r| row_to_user(&r)).transpose()
    }

    async fn find_by_email(&self, email: &Email) -> Result<Option<User>, DomainError> {
        let row =
            sqlx::query("SELECT id, username, email, password_hash, personal_org_id FROM users WHERE email = ?")
                .bind(email.as_str())
                .fetch_optional(&self.pool)
                .await
                .map_err(to_internal)?;
        row.map(|r| row_to_user(&r)).transpose()
    }

    async fn find_by_username(&self, username: &str) -> Result<Option<User>, DomainError> {
        let row =
            sqlx::query("SELECT id, username, email, password_hash, personal_org_id FROM users WHERE username = ?")
                .bind(username)
                .fetch_optional(&self.pool)
                .await
                .map_err(to_internal)?;
        row.map(|r| row_to_user(&r)).transpose()
    }

    async fn save(&self, user: User) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO users (id, username, email, password_hash, personal_org_id) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(user.id.as_str())
        .bind(&user.username)
        .bind(user.email.as_str())
        .bind(user.password_hash.as_str())
        .bind(user.personal_org_id.as_str())
        .execute(&self.pool)
        .await
        .map_err(to_internal)?;
        Ok(())
    }

    async fn exists_any(&self) -> Result<bool, DomainError> {
        let row = sqlx::query("SELECT COUNT(*) as cnt FROM users")
            .fetch_one(&self.pool)
            .await
            .map_err(to_internal)?;
        let count: i64 = row.get("cnt");
        Ok(count > 0)
    }
}

// --- SqliteOrgRepo ---

#[derive(Clone)]
pub struct SqliteOrgRepo {
    pool: SqlitePool,
}

impl SqliteOrgRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl OrgRepository for SqliteOrgRepo {
    async fn find_by_id(&self, id: &OrgId) -> Result<Option<Organization>, DomainError> {
        let row = sqlx::query("SELECT id, name, display_name FROM orgs WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(to_internal)?;
        Ok(row.map(|r| row_to_org(&r)))
    }

    async fn find_by_name(&self, name: &str) -> Result<Option<Organization>, DomainError> {
        let row = sqlx::query("SELECT id, name, display_name FROM orgs WHERE name = ?")
            .bind(name)
            .fetch_optional(&self.pool)
            .await
            .map_err(to_internal)?;
        Ok(row.map(|r| row_to_org(&r)))
    }

    async fn save(&self, org: Organization) -> Result<(), DomainError> {
        sqlx::query("INSERT INTO orgs (id, name, display_name) VALUES (?, ?, ?)")
            .bind(org.id.as_str())
            .bind(&org.name)
            .bind(&org.display_name)
            .execute(&self.pool)
            .await
            .map_err(to_internal)?;
        Ok(())
    }
}

// --- SqliteMembershipRepo ---

#[derive(Clone)]
pub struct SqliteMembershipRepo {
    pool: SqlitePool,
}

impl SqliteMembershipRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl MembershipRepository for SqliteMembershipRepo {
    async fn find_by_user_and_org(
        &self,
        user_id: &UserId,
        org_id: &OrgId,
    ) -> Result<Option<Membership>, DomainError> {
        let row = sqlx::query(
            "SELECT id, user_id, org_id, role FROM memberships WHERE user_id = ? AND org_id = ?",
        )
        .bind(user_id.as_str())
        .bind(org_id.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(to_internal)?;
        Ok(row.map(|r| row_to_membership(&r)))
    }

    async fn list_by_user(&self, user_id: &UserId) -> Result<Vec<Membership>, DomainError> {
        let rows =
            sqlx::query("SELECT id, user_id, org_id, role FROM memberships WHERE user_id = ?")
                .bind(user_id.as_str())
                .fetch_all(&self.pool)
                .await
                .map_err(to_internal)?;
        Ok(rows.iter().map(|r| row_to_membership(r)).collect())
    }

    async fn list_by_org(&self, org_id: &OrgId) -> Result<Vec<Membership>, DomainError> {
        let rows =
            sqlx::query("SELECT id, user_id, org_id, role FROM memberships WHERE org_id = ?")
                .bind(org_id.as_str())
                .fetch_all(&self.pool)
                .await
                .map_err(to_internal)?;
        Ok(rows.iter().map(|r| row_to_membership(r)).collect())
    }

    async fn save(&self, membership: Membership) -> Result<(), DomainError> {
        sqlx::query("INSERT INTO memberships (id, user_id, org_id, role) VALUES (?, ?, ?, ?)")
            .bind(membership.id.as_str())
            .bind(membership.user_id.as_str())
            .bind(membership.org_id.as_str())
            .bind(role_to_str(&membership.role))
            .execute(&self.pool)
            .await
            .map_err(to_internal)?;
        Ok(())
    }
}

// --- SqliteInviteCodeRepo ---

fn row_to_invite(row: &sqlx::sqlite::SqliteRow) -> InviteCode {
    let id: String = row.get("id");
    let code: String = row.get("code");
    let used: i32 = row.get("used");
    InviteCode {
        id: InviteCodeId::new(id),
        code,
        used: used != 0,
    }
}

#[derive(Clone)]
pub struct SqliteInviteCodeRepo {
    pool: SqlitePool,
}

impl SqliteInviteCodeRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl InviteCodeRepository for SqliteInviteCodeRepo {
    async fn find_by_code(&self, code: &str) -> Result<Option<InviteCode>, DomainError> {
        let row = sqlx::query("SELECT id, code, used FROM invite_codes WHERE code = ?")
            .bind(code)
            .fetch_optional(&self.pool)
            .await
            .map_err(to_internal)?;
        Ok(row.map(|r| row_to_invite(&r)))
    }

    async fn save(&self, invite: InviteCode) -> Result<(), DomainError> {
        sqlx::query("INSERT INTO invite_codes (id, code, used) VALUES (?, ?, ?)")
            .bind(invite.id.as_str())
            .bind(&invite.code)
            .bind(invite.used as i32)
            .execute(&self.pool)
            .await
            .map_err(to_internal)?;
        Ok(())
    }

    async fn mark_used(&self, code: &str) -> Result<(), DomainError> {
        sqlx::query("UPDATE invite_codes SET used = 1 WHERE code = ?")
            .bind(code)
            .execute(&self.pool)
            .await
            .map_err(to_internal)?;
        Ok(())
    }

    async fn list_unused(&self) -> Result<Vec<InviteCode>, DomainError> {
        let rows = sqlx::query("SELECT id, code, used FROM invite_codes WHERE used = 0")
            .fetch_all(&self.pool)
            .await
            .map_err(to_internal)?;
        Ok(rows.iter().map(|r| row_to_invite(r)).collect())
    }
}

// --- SqliteRepoRepo ---

fn visibility_to_str(v: &Visibility) -> &'static str {
    match v {
        Visibility::Public => "public",
        Visibility::Private => "private",
    }
}

fn str_to_visibility(s: &str) -> Visibility {
    match s {
        "private" => Visibility::Private,
        _ => Visibility::Public,
    }
}

fn row_to_repo(row: &sqlx::sqlite::SqliteRow) -> Repository {
    let id: String = row.get("id");
    let org_id: String = row.get("org_id");
    let name: String = row.get("name");
    let description: String = row.get("description");
    let visibility: String = row.get("visibility");
    Repository::new(
        RepoId::new(id),
        OrgId::new(org_id),
        name,
        description,
        str_to_visibility(&visibility),
    )
}

#[derive(Clone)]
pub struct SqliteRepoRepo {
    pool: SqlitePool,
}

impl SqliteRepoRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl RepoRepository for SqliteRepoRepo {
    async fn find_by_id(&self, id: &RepoId) -> Result<Option<Repository>, DomainError> {
        let row = sqlx::query(
            "SELECT id, org_id, name, description, visibility FROM repositories WHERE id = ?",
        )
        .bind(id.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(to_internal)?;
        Ok(row.map(|r| row_to_repo(&r)))
    }

    async fn find_by_org_and_name(
        &self,
        org_id: &OrgId,
        name: &str,
    ) -> Result<Option<Repository>, DomainError> {
        let row = sqlx::query(
            "SELECT id, org_id, name, description, visibility FROM repositories WHERE org_id = ? AND name = ?",
        )
        .bind(org_id.as_str())
        .bind(name)
        .fetch_optional(&self.pool)
        .await
        .map_err(to_internal)?;
        Ok(row.map(|r| row_to_repo(&r)))
    }

    async fn list_by_org(&self, org_id: &OrgId) -> Result<Vec<Repository>, DomainError> {
        let rows = sqlx::query(
            "SELECT id, org_id, name, description, visibility FROM repositories WHERE org_id = ?",
        )
        .bind(org_id.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(to_internal)?;
        Ok(rows.iter().map(|r| row_to_repo(r)).collect())
    }

    async fn save(&self, repo: Repository) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO repositories (id, org_id, name, description, visibility) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(repo.id.as_str())
        .bind(repo.org_id.as_str())
        .bind(&repo.name)
        .bind(&repo.description)
        .bind(visibility_to_str(&repo.visibility))
        .execute(&self.pool)
        .await
        .map_err(to_internal)?;
        Ok(())
    }
}
