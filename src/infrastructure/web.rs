use askama::Template;
use askama_web::WebTemplate;
use axum::extract::{FromRef, State};
use axum::response::Redirect;
use axum::{Form, Router, routing::get};
use axum_extra::extract::cookie::{Cookie, Key, SignedCookieJar};
use serde::Deserialize;
use std::net::SocketAddr;

use crate::application::login::{LoginInput, login};
use crate::domain::repository::user_repo::UserRepository;
use crate::infrastructure::password::StubHasher;
use crate::infrastructure::repository::sqlite::SqliteUserRepo;

const COOKIE_NAME: &str = "steid_uid";

#[derive(Clone)]
pub struct AppState {
    pub users: SqliteUserRepo,
    pub hasher: StubHasher,
    pub cookie_key: Key,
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
}

#[derive(Template, WebTemplate)]
#[template(path = "login.html")]
struct LoginTemplate {
    error: Option<String>,
}

// --- Handlers ---

#[derive(Deserialize)]
struct LoginForm {
    username: String,
    password: String,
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
    })
}

async fn login_page() -> LoginTemplate {
    LoginTemplate { error: None }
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
        }),
    }
}

async fn logout_handler(jar: SignedCookieJar) -> (SignedCookieJar, Redirect) {
    let jar = jar.remove(Cookie::from(COOKIE_NAME));
    (jar, Redirect::to("/login"))
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index_handler))
        .route("/login", get(login_page).post(login_submit))
        .route("/logout", get(logout_handler))
        .with_state(state)
}

pub async fn serve(addr: SocketAddr, state: AppState) {
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, router(state)).await.unwrap();
}
