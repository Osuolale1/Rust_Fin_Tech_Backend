use crate::auth::{auth_middleware, AuthState};
use crate::handlers::{
    get_profile, get_transaction, get_transactions, initiate_payout, login, register,
};
use crate::webhook::handle_paystack_webhook;
use axum::{
    middleware,
    routing::{get, post},
    Router,
};

pub fn create_router(auth_state: AuthState) -> Router {
    let public_routes = Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/webhooks/paystack", post(handle_paystack_webhook));

    let protected_routes = Router::new()
        .route("/auth/profile", get(get_profile))
        .route("/payouts", post(initiate_payout))
        .route("/transactions", get(get_transactions))
        .route("/transactions/:id", get(get_transaction))
        .layer(middleware::from_fn_with_state(
            auth_state.clone(),
            auth_middleware,
        ));

    Router::new()
        .merge(public_routes)
        .merge(protected_routes)
        .with_state(auth_state.db)
}
