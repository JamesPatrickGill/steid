use askama::Template;
use askama_web::WebTemplate;
use axum::{Router, routing::get};
use std::net::SocketAddr;

#[derive(Template, WebTemplate)]
#[template(path = "index.html")]
struct IndexTemplate {
    name: String,
}

async fn index() -> IndexTemplate {
    IndexTemplate {
        name: "steid".to_string(),
    }
}

pub fn router() -> Router {
    Router::new().route("/", get(index))
}

pub async fn serve(addr: SocketAddr) {
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, router()).await.unwrap();
}
