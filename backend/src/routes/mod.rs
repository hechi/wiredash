use crate::state::AppState;
use axum::{
    routing::{delete, get, patch, post},
    Router,
};

mod account;
mod audit;
mod clients;
mod common;
mod dashboard;
mod exit_nodes;
mod networks;
mod settings;
mod subnets;
mod users;

pub use common::health;

pub const LOGIN_WINDOW_SECS: i64 = account::WINDOW_SECS;

pub fn api() -> Router<AppState> {
    Router::new()
        .route("/health", get(common::health))
        .route("/status", get(common::status))
        .route("/auth/login", post(account::login))
        .route("/auth/logout", post(account::logout))
        .route("/auth/invite", get(account::invite_info))
        .route("/auth/accept-invite", post(account::accept_invite))
        .route(
            "/auth/reset",
            get(account::reset_info).post(account::reset_password),
        )
        .route("/me/password", post(account::change_password))
        .route("/me", get(account::me))
        .route("/dashboard", get(dashboard::get))
        .route("/networks", get(networks::list).post(networks::create))
        .route(
            "/networks/:id",
            get(networks::detail)
                .patch(networks::update)
                .delete(networks::remove),
        )
        .route("/networks/:id/subnets", post(subnets::add))
        .route("/networks/:id/subnets/:sid", delete(subnets::remove))
        .route("/networks/:id/subnets/:sid/approve", post(subnets::approve))
        .route("/policy/resync", post(subnets::resync))
        .route("/clients", get(clients::list).post(clients::create))
        .route(
            "/clients/:id",
            get(clients::detail)
                .patch(clients::rename)
                .delete(clients::remove),
        )
        .route("/exit-nodes", get(exit_nodes::list))
        .route("/exit-nodes/register", post(exit_nodes::register))
        .route("/exit-nodes/:id/approve", post(exit_nodes::approve))
        .route("/users", get(users::list))
        .route("/users/invite", post(users::invite))
        .route("/users/:id", patch(users::update).delete(users::remove))
        .route("/users/:id/resend-invite", post(users::resend_invite))
        .route("/users/:id/reset-password", post(users::reset_password))
        .route("/audit", get(audit::list))
        .route("/settings", get(settings::get).put(settings::update))
}
