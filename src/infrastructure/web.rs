use askama::Template;
use askama_web::WebTemplate;
use axum::extract::{FromRef, FromRequestParts, Path, State};
use axum::http::StatusCode;
use axum::response::Redirect;
use axum::{Form, Router, routing::get};
use axum_extra::extract::cookie::{Cookie, Key, SignedCookieJar};
use axum::http::request::Parts;
use serde::Deserialize;
use std::net::SocketAddr;

use crate::application::config::{AppConfig, RegistrationPolicy};
use crate::application::create_invite::create_invite;
use crate::application::create_repo::{CreateRepoInput, create_repo};
use crate::application::login::{LoginInput, login};
use crate::application::register_user::{RegisterUserInput, register_user};
use crate::domain::id::UserId;
use crate::domain::repo::Visibility;
use crate::domain::repository::invite_repo::InviteCodeRepository;
use crate::domain::repository::org_repo::OrgRepository;
use crate::domain::repository::repo_repo::RepoRepository;
use crate::domain::repository::user_repo::UserRepository;
use crate::domain::user::User;
use crate::infrastructure::git_storage::DiskGitStorage;
use crate::infrastructure::password::Argon2Hasher;
use crate::infrastructure::repository::sqlite::{
    SqliteInviteCodeRepo, SqliteMembershipRepo, SqliteOrgRepo, SqliteRepoRepo, SqliteUserRepo,
};

const COOKIE_NAME: &str = "steid_uid";

#[derive(Clone)]
pub struct AppState {
    pub users: SqliteUserRepo,
    pub orgs: SqliteOrgRepo,
    pub memberships: SqliteMembershipRepo,
    pub invites: SqliteInviteCodeRepo,
    pub repos: SqliteRepoRepo,
    pub git_storage: DiskGitStorage,
    pub hasher: Argon2Hasher,
    pub cookie_key: Key,
    pub config: AppConfig,
}

impl FromRef<AppState> for Key {
    fn from_ref(state: &AppState) -> Self {
        state.cookie_key.clone()
    }
}

pub struct AuthUser(User);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = Redirect;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let jar: SignedCookieJar<Key> = SignedCookieJar::from_request_parts(parts, state)
            .await
            .map_err(|_| Redirect::to("/login"))?;

        let uid = jar
            .get(COOKIE_NAME)
            .map(|c| c.value().to_string())
            .ok_or(Redirect::to("/login"))?;

        let user = state
            .users
            .find_by_id(&UserId::new(uid))
            .await
            .ok()
            .flatten()
            .ok_or(Redirect::to("/login"))?;

        Ok(AuthUser(user))
    }
}

// --- Templates ---

#[derive(Template, WebTemplate)]
#[template(path = "login.html")]
struct LoginTemplate {
    error: Option<String>,
    show_register: bool,
}

#[derive(Template, WebTemplate)]
#[template(path = "invites.html")]
struct InvitesTemplate {
    codes: Vec<String>,
}

#[derive(Template, WebTemplate)]
#[template(path = "register.html")]
struct RegisterTemplate {
    error: Option<String>,
    show_invite_code: bool,
}

struct RepoInfo {
    name: String,
    description: String,
}

#[derive(Template, WebTemplate)]
#[template(path = "profile.html")]
struct ProfileTemplate {
    name: String,
    display_name: String,
    repos: Vec<RepoInfo>,
    is_owner: bool,
    show_invites: bool,
}

#[derive(Template, WebTemplate)]
#[template(path = "new_repo.html")]
struct NewRepoTemplate {
    error: Option<String>,
}

#[derive(Template, WebTemplate)]
#[template(path = "repo.html")]
struct RepoTemplate {
    owner: String,
    name: String,
    description: String,
    visibility: String,
}

#[derive(Template, WebTemplate)]
#[template(path = "not_found.html")]
struct NotFoundTemplate;

// --- Handlers ---

#[derive(Deserialize)]
struct LoginForm {
    username: String,
    password: String,
}

#[derive(Deserialize)]
struct RegisterForm {
    username: String,
    email: String,
    password: String,
    invite_code: Option<String>,
}

async fn resolve_org_name(state: &AppState, user: &User) -> String {
    state
        .orgs
        .find_by_id(&user.personal_org_id)
        .await
        .ok()
        .flatten()
        .map(|o| o.name)
        .unwrap_or_default()
}

async fn index_handler(
    AuthUser(user): AuthUser,
    State(state): State<AppState>,
) -> Redirect {
    let org_name = resolve_org_name(&state, &user).await;
    Redirect::to(&format!("/{org_name}"))
}

async fn login_page(
    jar: SignedCookieJar,
    State(state): State<AppState>,
) -> Result<Redirect, LoginTemplate> {
    if let Some(uid) = jar.get(COOKIE_NAME).map(|c| c.value().to_string()) {
        if let Some(user) = state.users.find_by_id(&UserId::new(uid)).await.ok().flatten() {
            let org_name = resolve_org_name(&state, &user).await;
            return Ok(Redirect::to(&format!("/{org_name}")));
        }
    }
    Err(LoginTemplate {
        error: None,
        show_register: state.config.registration.allows_registration(),
    })
}

async fn login_submit(
    jar: SignedCookieJar,
    State(state): State<AppState>,
    Form(form): Form<LoginForm>,
) -> Result<(SignedCookieJar, Redirect), LoginTemplate> {
    let result = login(
        LoginInput {
            username: form.username,
            password: form.password,
        },
        &state.users,
        &state.hasher,
    )
    .await;

    match result {
        Ok(user_id) => {
            let user = state
                .users
                .find_by_id(&user_id)
                .await
                .ok()
                .flatten()
                .unwrap();
            let org_name = resolve_org_name(&state, &user).await;
            let jar = jar.add(Cookie::new(COOKIE_NAME, user_id.to_string()));
            Ok((jar, Redirect::to(&format!("/{org_name}"))))
        }
        Err(_) => Err(LoginTemplate {
            error: Some("invalid username or password".into()),
            show_register: state.config.registration.allows_registration(),
        }),
    }
}

async fn logout_handler(jar: SignedCookieJar) -> (SignedCookieJar, Redirect) {
    let jar = jar.remove(Cookie::from(COOKIE_NAME));
    (jar, Redirect::to("/login"))
}

async fn invites_page(
    AuthUser(_user): AuthUser,
    State(state): State<AppState>,
) -> Result<InvitesTemplate, Redirect> {
    if !state.config.registration.allows_invites() {
        return Err(Redirect::to("/"));
    }

    let unused = state.invites.list_unused().await.unwrap_or_default();
    let codes = unused.into_iter().map(|i| i.code).collect();

    Ok(InvitesTemplate { codes })
}

async fn invites_create(
    AuthUser(_user): AuthUser,
    State(state): State<AppState>,
) -> Result<Redirect, Redirect> {
    if !state.config.registration.allows_invites() {
        return Err(Redirect::to("/"));
    }

    create_invite(&state.invites).await.ok();

    Ok(Redirect::to("/invites"))
}

async fn register_page(
    State(state): State<AppState>,
) -> Result<RegisterTemplate, Redirect> {
    if state.config.registration == RegistrationPolicy::Personal {
        return Err(Redirect::to("/login"));
    }

    Ok(RegisterTemplate {
        error: None,
        show_invite_code: state.config.registration == RegistrationPolicy::Invite,
    })
}

async fn register_submit(
    State(state): State<AppState>,
    Form(form): Form<RegisterForm>,
) -> Result<Redirect, RegisterTemplate> {
    let show_invite_code = state.config.registration == RegistrationPolicy::Invite;

    let result = register_user(
        &state.config.registration,
        RegisterUserInput {
            username: form.username,
            email: form.email,
            password: form.password,
            invite_code: form.invite_code,
        },
        &state.users,
        &state.orgs,
        &state.memberships,
        &state.invites,
        &state.hasher,
    )
    .await;

    match result {
        Ok(_) => Ok(Redirect::to("/login")),
        Err(e) => Err(RegisterTemplate {
            error: Some(e.to_string()),
            show_invite_code,
        }),
    }
}

async fn profile_handler(
    jar: SignedCookieJar,
    Path(owner): Path<String>,
    State(state): State<AppState>,
) -> Result<ProfileTemplate, (StatusCode, NotFoundTemplate)> {
    let org = state
        .orgs
        .find_by_name(&owner)
        .await
        .ok()
        .flatten()
        .ok_or((StatusCode::NOT_FOUND, NotFoundTemplate))?;

    let repos = state
        .repos
        .list_by_org(&org.id)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| RepoInfo {
            name: r.name,
            description: r.description,
        })
        .collect();

    let is_owner = if let Some(uid) = jar.get(COOKIE_NAME).map(|c| c.value().to_string()) {
        state
            .users
            .find_by_id(&UserId::new(uid))
            .await
            .ok()
            .flatten()
            .map(|u| u.personal_org_id == org.id)
            .unwrap_or(false)
    } else {
        false
    };

    Ok(ProfileTemplate {
        name: org.name,
        display_name: org.display_name,
        repos,
        is_owner,
        show_invites: is_owner && state.config.registration.allows_invites(),
    })
}

#[derive(Deserialize)]
struct NewRepoForm {
    name: String,
    description: Option<String>,
    visibility: Option<String>,
}

async fn new_repo_page(
    AuthUser(user): AuthUser,
    Path(owner): Path<String>,
    State(state): State<AppState>,
) -> Result<NewRepoTemplate, (StatusCode, NotFoundTemplate)> {
    let org = state
        .orgs
        .find_by_name(&owner)
        .await
        .ok()
        .flatten()
        .ok_or((StatusCode::NOT_FOUND, NotFoundTemplate))?;

    if user.personal_org_id != org.id {
        return Err((StatusCode::NOT_FOUND, NotFoundTemplate));
    }

    Ok(NewRepoTemplate { error: None })
}

async fn new_repo_submit(
    AuthUser(user): AuthUser,
    Path(owner): Path<String>,
    State(state): State<AppState>,
    Form(form): Form<NewRepoForm>,
) -> Result<Redirect, NewRepoTemplate> {
    let org = state
        .orgs
        .find_by_name(&owner)
        .await
        .ok()
        .flatten()
        .ok_or(NewRepoTemplate {
            error: Some("org not found".into()),
        })?;

    if user.personal_org_id != org.id {
        return Err(NewRepoTemplate {
            error: Some("unauthorized".into()),
        });
    }

    let visibility = match form.visibility.as_deref() {
        Some("private") => Visibility::Private,
        _ => Visibility::Public,
    };

    let repo_name = form.name.trim().to_string();

    let input = CreateRepoInput {
        name: form.name,
        description: form.description.unwrap_or_default(),
        visibility,
        org_name: org.name.clone(),
    };

    match create_repo(&org.id, input, &state.repos, &state.git_storage).await {
        Ok(_) => Ok(Redirect::to(&format!("/{}/repo/{}", owner, repo_name))),
        Err(e) => Err(NewRepoTemplate {
            error: Some(e.to_string()),
        }),
    }
}

async fn repo_handler(
    Path((owner, name)): Path<(String, String)>,
    State(state): State<AppState>,
) -> Result<RepoTemplate, (StatusCode, NotFoundTemplate)> {
    let org = state
        .orgs
        .find_by_name(&owner)
        .await
        .ok()
        .flatten()
        .ok_or((StatusCode::NOT_FOUND, NotFoundTemplate))?;

    let repo = state
        .repos
        .find_by_org_and_name(&org.id, &name)
        .await
        .ok()
        .flatten()
        .ok_or((StatusCode::NOT_FOUND, NotFoundTemplate))?;

    let visibility = match repo.visibility {
        Visibility::Public => "public",
        Visibility::Private => "private",
    };

    Ok(RepoTemplate {
        owner,
        name: repo.name,
        description: repo.description,
        visibility: visibility.to_string(),
    })
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index_handler))
        .route("/login", get(login_page).post(login_submit))
        .route("/logout", get(logout_handler))
        .route("/invites", get(invites_page).post(invites_create))
        .route("/register", get(register_page).post(register_submit))
        .route("/{owner}/repo/new", get(new_repo_page).post(new_repo_submit))
        .route("/{owner}/repo/{name}", get(repo_handler))
        .route("/{owner}", get(profile_handler))
        .with_state(state)
}

pub async fn serve(addr: SocketAddr, state: AppState) {
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, router(state)).await.unwrap();
}
