use axum::{Router, response::Html, routing::get};
use std::net::SocketAddr;

async fn index() -> Html<&'static str> {
    Html("<h1>steid</h1>")
}

pub fn router() -> Router {
    Router::new().route("/", get(index))
}

pub async fn serve(addr: SocketAddr) {
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, router()).await.unwrap();
}
