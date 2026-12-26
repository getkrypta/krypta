//! Checkout against a stand-in for Stripe on this machine, for the races a
//! real Stripe could never be made to lose on demand.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use tokio::sync::Semaphore;
use uuid::Uuid;

use super::{
    routes::{CheckoutBody, checkout, webhook},
    stripe::StripeContext,
};
use crate::{
    accounts::{
        admin::account_lifecycle::{
            DeletionRequester, resume_account_deletion, run_account_deletion,
        },
        auth::extractor::SessionUser,
    },
    error::{ApiError, ApiJson, ApiResult},
    state::AppState,
};

const WEBHOOK_SECRET: &str = "whsec_checkout_tests";

#[derive(Clone)]
struct FakeStripe {
    sessions: Arc<Mutex<HashMap<String, &'static str>>>,
    subscriptions: Arc<Mutex<HashMap<String, &'static str>>>,
    refuses_to_cancel: Arc<Mutex<bool>>,
    /// Creating a session signals `creating`, then waits for `may_create`.
    creating: Arc<Semaphore>,
    may_create: Arc<Semaphore>,
}

impl FakeStripe {
    fn open_sessions(&self) -> usize {
        let sessions = self.sessions.lock().unwrap();
        sessions
            .values()
            .filter(|status| **status == "open")
            .count()
    }

    fn subscription(&self, id: &str) -> &'static str {
        self.subscriptions.lock().unwrap()[id]
    }

    async fn wait_until_creating(&self) {
        let signal = tokio::time::timeout(Duration::from_secs(10), self.creating.acquire());
        signal
            .await
            .expect("checkout reached Stripe")
            .unwrap()
            .forget();
    }
}

fn session_json(id: &str, status: &str) -> Value {
    json!({
        "id": id,
        "object": "checkout.session",
        "automatic_tax": { "enabled": false },
        "created": 1,
        "custom_fields": [],
        "custom_text": {},
        "expires_at": 1,
        "livemode": false,
        "mode": "subscription",
        "payment_method_types": [],
        "payment_status": "paid",
        "shipping_options": [],
        "status": status,
        "url": format!("https://pay.invalid/{id}")
    })
}

fn subscription_json(id: &str, status: &str) -> Value {
    json!({
        "id": id,
        "object": "subscription",
        "customer": "cus_test",
        "status": status,
        "created": 1,
        "currency": "usd",
        "cancel_at_period_end": false,
        "collection_method": "charge_automatically",
        "livemode": false,
        "metadata": {},
        "start_date": 1,
        "billing_cycle_anchor": 1,
        "billing_mode": { "type": "classic" },
        "billing_schedules": [],
        "discounts": [],
        "automatic_tax": { "enabled": false },
        "payment_settings": {},
        "invoice_settings": { "issuer": { "type": "self" } },
        "items": { "object": "list", "has_more": false, "url": "/", "data": [] }
    })
}

async fn create_session(State(stripe): State<FakeStripe>) -> Json<Value> {
    stripe.creating.add_permits(1);
    stripe.may_create.acquire().await.unwrap().forget();
    let id = format!("cs_test_{}", Uuid::new_v4().simple());
    stripe.sessions.lock().unwrap().insert(id.clone(), "open");
    Json(session_json(&id, "open"))
}

async fn read_session(State(stripe): State<FakeStripe>, Path(id): Path<String>) -> Json<Value> {
    Json(session_json(&id, stripe.sessions.lock().unwrap()[&id]))
}

async fn expire_session(State(stripe): State<FakeStripe>, Path(id): Path<String>) -> Json<Value> {
    let mut sessions = stripe.sessions.lock().unwrap();
    sessions.insert(id.clone(), "expired");
    Json(session_json(&id, "expired"))
}

async fn read_subscription(
    State(stripe): State<FakeStripe>,
    Path(id): Path<String>,
) -> Json<Value> {
    Json(subscription_json(&id, stripe.subscription(&id)))
}

async fn cancel_subscription(
    State(stripe): State<FakeStripe>,
    Path(id): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    let mut subscriptions = stripe.subscriptions.lock().unwrap();
    if *stripe.refuses_to_cancel.lock().unwrap() || subscriptions[&id] == "canceled" {
        return Err(StatusCode::NOT_FOUND);
    }
    subscriptions.insert(id.clone(), "canceled");
    Ok(Json(subscription_json(&id, "canceled")))
}

/// A state that bills through a stand-in, over a pool of `connections`.
async fn billing_state(connections: u32) -> (AppState, FakeStripe) {
    // Already installed by an earlier test in this process, or by this one.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let fake = FakeStripe {
        sessions: Arc::default(),
        subscriptions: Arc::default(),
        refuses_to_cancel: Arc::default(),
        creating: Arc::new(Semaphore::new(0)),
        may_create: Arc::new(Semaphore::new(0)),
    };
    let app = Router::new()
        .route("/v1/checkout/sessions", post(create_session))
        .route("/v1/checkout/sessions/{id}", get(read_session))
        .route("/v1/checkout/sessions/{id}/expire", post(expire_session))
        .route(
            "/v1/subscriptions/{id}",
            get(read_subscription).delete(cancel_subscription),
        )
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let mut state = AppState::for_tests(crate::mail::Mailer::capture()).await;
    state.db = sqlx::postgres::PgPoolOptions::new()
        .max_connections(connections)
        .acquire_timeout(Duration::from_secs(3))
        .connect_with(crate::test_db::options().await)
        .await
        .unwrap();
    state.stripe = Some(Arc::new(StripeContext {
        client: stripe::ClientBuilder::new("sk_test_stand_in")
            .url(format!("http://{address}"))
            .build()
            .unwrap(),
        webhook_secret: WEBHOOK_SECRET.to_string(),
        portal_return_url: "http://localhost/".to_string(),
        price_monthly: "price_monthly".to_string(),
        price_yearly: "price_yearly".to_string(),
    }));
    (state, fake)
}

async fn account(state: &AppState) -> Uuid {
    let user_id = Uuid::now_v7();
    sqlx::query("INSERT INTO users (id, email, password_hash) VALUES ($1, $2, 'checkout-test')")
        .bind(user_id)
        .bind(format!("checkout-{user_id}@example.com"))
        .execute(&state.db)
        .await
        .unwrap();
    user_id
}

async fn begin_deletion(state: &AppState, user_id: Uuid) {
    sqlx::query("UPDATE users SET deletion_started_at = now() WHERE id = $1")
        .bind(user_id)
        .execute(&state.db)
        .await
        .unwrap();
}

async fn remove(state: &AppState, user_id: Uuid) {
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user_id)
        .execute(&state.db)
        .await
        .unwrap();
}

async fn pending(state: &AppState, user_id: Uuid) -> Option<String> {
    sqlx::query_scalar("SELECT stripe_session_id FROM pending_checkouts WHERE user_id = $1")
        .bind(user_id)
        .fetch_optional(&state.db)
        .await
        .unwrap()
}

/// What the browser is sent to, if anything.
async fn check_out(state: AppState, user_id: Uuid) -> Result<String, ApiError> {
    let user = SessionUser {
        user_id,
        second_factor_verified: false,
    };
    let body = CheckoutBody {
        interval: "monthly".to_string(),
    };
    let response = checkout(State(state), user, ApiJson(body)).await?;
    let response = serde_json::to_value(&response).unwrap();
    Ok(response["data"]["url"].as_str().unwrap().to_string())
}

/// Delivers the event Stripe sends once `session_id` has been paid.
async fn deliver_completion(
    state: &AppState,
    user_id: Uuid,
    session_id: &str,
    subscription_id: &str,
) -> ApiResult<Value> {
    let mut session = session_json(session_id, "complete");
    session["client_reference_id"] = json!(user_id.to_string());
    session["customer"] = json!(format!("cus_{user_id}"));
    session["subscription"] = json!(subscription_id);
    session["metadata"] = json!({ "plan_id": "pro" });
    let body = json!({
        "id": format!("evt_{}", Uuid::now_v7()),
        "object": "event",
        "type": "checkout.session.completed",
        "api_version": "2020-08-27",
        "created": 1,
        "livemode": false,
        "pending_webhooks": 0,
        "request": null,
        "data": { "object": session }
    })
    .to_string();
    let timestamp = time::OffsetDateTime::now_utc().unix_timestamp();
    let mut mac = Hmac::<Sha256>::new_from_slice(WEBHOOK_SECRET.as_bytes()).unwrap();
    mac.update(format!("{timestamp}.{body}").as_bytes());
    let signature = hex::encode(mac.finalize().into_bytes());
    let mut headers = HeaderMap::new();
    headers.insert(
        "stripe-signature",
        format!("t={timestamp},v1={signature}").parse().unwrap(),
    );
    webhook(State(state.clone()), headers, Bytes::from(body)).await
}

#[tokio::test]
async fn a_deletion_that_overtakes_a_checkout_leaves_nothing_to_pay() {
    let (state, stripe) = billing_state(5).await;
    let user_id = account(&state).await;

    let buying = tokio::spawn(check_out(state.clone(), user_id));
    stripe.wait_until_creating().await;
    let deleting = run_account_deletion(&state, DeletionRequester::Holder, user_id);
    tokio::time::timeout(Duration::from_secs(10), deleting)
        .await
        .expect("a deletion does not wait for Stripe")
        .unwrap();
    stripe.may_create.add_permits(1);

    assert!(matches!(
        buying.await.unwrap(),
        Err(ApiError::CheckoutInProgress)
    ));
    assert_eq!(stripe.sessions.lock().unwrap().len(), 1);
    assert_eq!(stripe.open_sessions(), 0);
}

#[tokio::test]
async fn an_account_being_deleted_cannot_open_a_checkout() {
    let (state, stripe) = billing_state(5).await;
    let user_id = account(&state).await;
    begin_deletion(&state, user_id).await;
    stripe.may_create.add_permits(1);

    // The session was checked before the deletion began.
    assert!(matches!(
        check_out(state.clone(), user_id).await,
        Err(ApiError::Unauthorized)
    ));
    assert!(stripe.sessions.lock().unwrap().is_empty());
    remove(&state, user_id).await;
}

#[tokio::test]
async fn a_checkout_waiting_for_stripe_holds_no_connection() {
    let (state, stripe) = billing_state(1).await;
    let user_id = account(&state).await;

    let buying = tokio::spawn(check_out(state.clone(), user_id));
    stripe.wait_until_creating().await;
    state
        .db
        .acquire()
        .await
        .expect("the only connection is free while Stripe answers");
    stripe.may_create.add_permits(1);

    assert!(buying.await.unwrap().is_ok());
    remove(&state, user_id).await;
}

#[tokio::test]
async fn two_checkouts_at_once_hand_out_one_payable_session() {
    let (state, stripe) = billing_state(5).await;
    let user_id = account(&state).await;

    let first = tokio::spawn(check_out(state.clone(), user_id));
    stripe.wait_until_creating().await;
    let second = tokio::spawn(check_out(state.clone(), user_id));
    stripe.wait_until_creating().await;
    stripe.may_create.add_permits(2);

    assert!(first.await.unwrap().is_err());
    let url = second.await.unwrap().unwrap();
    assert_eq!(stripe.open_sessions(), 1);
    let recorded = pending(&state, user_id).await.unwrap();
    assert!(url.ends_with(&recorded));

    // One opened later closes the one before it.
    stripe.may_create.add_permits(1);
    let later = check_out(state.clone(), user_id).await.unwrap();
    assert_ne!(later, url);
    assert_eq!(stripe.open_sessions(), 1);
    remove(&state, user_id).await;
}

#[tokio::test]
async fn a_payment_for_an_account_that_is_gone_is_cancelled_at_stripe() {
    let (state, stripe) = billing_state(5).await;
    let user_id = Uuid::now_v7();
    stripe
        .subscriptions
        .lock()
        .unwrap()
        .insert("sub_gone".to_string(), "active");

    *stripe.refuses_to_cancel.lock().unwrap() = true;
    let refused = deliver_completion(&state, user_id, "cs_gone", "sub_gone").await;
    assert!(refused.is_err(), "Stripe has to deliver it again");

    *stripe.refuses_to_cancel.lock().unwrap() = false;
    for _ in 0..2 {
        let delivered = deliver_completion(&state, user_id, "cs_gone", "sub_gone").await;
        assert!(delivered.is_ok());
        assert_eq!(stripe.subscription("sub_gone"), "canceled");
    }
}

#[tokio::test]
async fn a_payment_that_beats_a_deletion_is_cancelled_and_the_deletion_finishes() {
    let (state, stripe) = billing_state(5).await;
    let user_id = account(&state).await;
    begin_deletion(&state, user_id).await;
    sqlx::query(
        "INSERT INTO pending_checkouts (user_id, stripe_session_id) VALUES ($1, 'cs_paid')",
    )
    .bind(user_id)
    .execute(&state.db)
    .await
    .unwrap();
    let paid = |map: &Mutex<HashMap<_, _>>, id: &str, status| {
        map.lock().unwrap().insert(id.to_string(), status);
    };
    paid(&stripe.sessions, "cs_paid", "complete");
    paid(&stripe.subscriptions, "sub_paid", "active");

    // Until the payment is dealt with, the deletion waits.
    assert!(matches!(
        resume_account_deletion(&state, user_id).await,
        Err(ApiError::CheckoutInProgress)
    ));
    deliver_completion(&state, user_id, "cs_paid", "sub_paid")
        .await
        .unwrap();

    assert_eq!(stripe.subscription("sub_paid"), "canceled");
    assert_eq!(pending(&state, user_id).await, None);
    resume_account_deletion(&state, user_id).await.unwrap();
}
