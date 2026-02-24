use askama::Template;
use askama_web::WebTemplate;
use axum::extract::{FromRef, State};
use axum::response::Redirect;
use axum::{Form, Router, routing::get};
use axum_extra::extract::cookie::{Cookie, Key, SignedCookieJar};
use serde::Deserialize;
use std::net::SocketAddr;

use crate::application::config::{AppConfig, RegistrationPolicy};
use crate::application::create_invite::create_invite;
use crate::application::login::{LoginInput, login};
use crate::application::register_user::{RegisterUserInput, register_user};
use crate::domain::repository::invite_repo::InviteCodeRepository;
use crate::domain::repository::user_repo::UserRepository;
use crate::infrastructure::password::StubHasher;
use crate::infrastructure::repository::sqlite::{
    SqliteInviteCodeRepo, SqliteMembershipRepo, SqliteOrgRepo, SqliteUserRepo,
};

const COOKIE_NAME: &str = "steid_uid";

#[derive(Clone)]
pub struct AppState {
    pub users: SqliteUserRepo,
    pub orgs: SqliteOrgRepo,
    pub memberships: SqliteMembershipRepo,
    pub invites: SqliteInviteCodeRepo,
    pub hasher: StubHasher,
    pub cookie_key: Key,
    pub config: AppConfig,
}

impl FromRef<AppState> for Key {
    fn from_ref(state: &AppState) -> Self {
        state.cookie_key.clone()
    }
}

// --- Templates ---

#[derive(Template, WebTemplate)]
#[template(path = "index.html")]
struct IndexTemplate {
    name: String,
    show_invites: bool,
}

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

async fn index_handler(
    jar: SignedCookieJar,
    State(state): State<AppState>,
) -> Result<IndexTemplate, Redirect> {
    let uid = jar
        .get(COOKIE_NAME)
        .map(|c| c.value().to_string())
        .ok_or(Redirect::to("/login"))?;

    let user = state
        .users
        .find_by_id(&crate::domain::id::UserId::new(uid))
        .await
        .ok()
        .flatten()
        .ok_or(Redirect::to("/login"))?;

    Ok(IndexTemplate {
        name: user.username,
        show_invites: state.config.registration.allows_invites(),
    })
}

async fn login_page(State(state): State<AppState>) -> LoginTemplate {
    LoginTemplate {
        error: None,
        show_register: state.config.registration.allows_registration(),
    }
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
            let jar = jar.add(Cookie::new(COOKIE_NAME, user_id.to_string()));
            Ok((jar, Redirect::to("/")))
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
    jar: SignedCookieJar,
    State(state): State<AppState>,
) -> Result<InvitesTemplate, Redirect> {
    jar.get(COOKIE_NAME).ok_or(Redirect::to("/login"))?;

    if !state.config.registration.allows_invites() {
        return Err(Redirect::to("/"));
    }

    let unused = state.invites.list_unused().await.unwrap_or_default();
    let codes = unused.into_iter().map(|i| i.code).collect();

    Ok(InvitesTemplate { codes })
}

async fn invites_create(
    jar: SignedCookieJar,
    State(state): State<AppState>,
) -> Result<Redirect, Redirect> {
    jar.get(COOKIE_NAME).ok_or(Redirect::to("/login"))?;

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

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index_handler))
        .route("/login", get(login_page).post(login_submit))
        .route("/logout", get(logout_handler))
        .route("/invites", get(invites_page).post(invites_create))
        .route("/register", get(register_page).post(register_submit))
        .with_state(state)
}

pub async fn serve(addr: SocketAddr, state: AppState) {
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, router(state)).await.unwrap();
}
