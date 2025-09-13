use crate::auth::create_jwt;
use crate::models::{
    AuthResponse, Claims, LoginRequest, PayoutRequest, PayoutResponse, RegisterRequest,
    TransactionResponse, TransactionStatus, UserResponse, User,
};
use crate::paystack::PaystackClient;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::Json,
    Extension,
};
use bcrypt::{hash, verify, DEFAULT_COST};
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use uuid::Uuid;
// Using f64 for amounts

// Authentication handlers
pub async fn register(
    State(db): State<PgPool>,
    Json(payload): Json<RegisterRequest>,
) -> Result<Json<Value>, StatusCode> {
    // Validate input
    if payload.username.is_empty() || payload.email.is_empty() || payload.password.is_empty() {
        return Ok(Json(json!({
            "error": "Username, email, and password are required"
        })));
    }

    if payload.password.len() < 6 {
        return Ok(Json(json!({
            "error": "Password must be at least 6 characters long"
        })));
    }

    // Hash password
    let password_hash = hash(&payload.password, DEFAULT_COST)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Insert user
    let row = sqlx::query(
        "INSERT INTO users (username, email, password_hash) VALUES ($1, $2, $3) RETURNING id, username, email, password_hash, created_at, updated_at"
    )
    .bind(&payload.username)
    .bind(&payload.email)
    .bind(&password_hash)
    .fetch_one(&db)
    .await
    .map_err(|e| {
        if e.to_string().contains("duplicate key") {
            StatusCode::CONFLICT
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    })?;

    let user = User {
        id: row.get("id"),
        username: row.get("username"),
        email: row.get("email"),
        password_hash: row.get("password_hash"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    };

    // Create JWT token
    let token = create_jwt(&user).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let response = AuthResponse {
        token,
        user: UserResponse::from(user),
    };

    Ok(Json(serde_json::to_value(response).unwrap()))
}

pub async fn login(
    State(db): State<PgPool>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<Value>, StatusCode> {
    // Find user by username
    let row = sqlx::query(
        "SELECT id, username, email, password_hash, created_at, updated_at FROM users WHERE username = $1"
    )
    .bind(&payload.username)
    .fetch_optional(&db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let row = match row {
        Some(row) => row,
        None => {
            return Ok(Json(json!({
                "error": "Invalid username or password"
            })));
        }
    };

    let user = User {
        id: row.get("id"),
        username: row.get("username"),
        email: row.get("email"),
        password_hash: row.get("password_hash"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    };

    // Verify password
    let is_valid = verify(&payload.password, &user.password_hash)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if !is_valid {
        return Ok(Json(json!({
            "error": "Invalid username or password"
        })));
    }

    // Create JWT token
    let token = create_jwt(&user).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let response = AuthResponse {
        token,
        user: UserResponse::from(user),
    };

    Ok(Json(serde_json::to_value(response).unwrap()))
}

pub async fn get_profile(
    Extension(claims): Extension<Claims>,
    State(db): State<PgPool>,
) -> Result<Json<Value>, StatusCode> {
    let user_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    let row = sqlx::query(
        "SELECT id, username, email, password_hash, created_at, updated_at FROM users WHERE id = $1"
    )
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    match row {
        Some(row) => {
            let user = User {
                id: row.get("id"),
                username: row.get("username"),
                email: row.get("email"),
                password_hash: row.get("password_hash"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            };
            Ok(Json(serde_json::to_value(UserResponse::from(user)).unwrap()))
        }
        None => Ok(Json(json!({
            "error": "User not found"
        }))),
    }
}

// Transaction handlers
pub async fn initiate_payout(
    Extension(claims): Extension<Claims>,
    State(db): State<PgPool>,
    Json(payload): Json<PayoutRequest>,
) -> Result<Json<Value>, StatusCode> {
    let user_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    // Validate input
    if payload.amount <= 0.0 {
        return Ok(Json(json!({
            "error": "Amount must be greater than zero"
        })));
    }

    if payload.bank_account_number.is_empty() || payload.bank_code.is_empty() {
        return Ok(Json(json!({
            "error": "Bank account number and bank code are required"
        })));
    }

    if payload.tx_reference.is_empty() {
        return Ok(Json(json!({
            "error": "Transaction reference is required for idempotency"
        })));
    }

    // Check for idempotency - if transaction with same reference exists, return it
    let existing_row = sqlx::query(
        "SELECT id, reference, amount, status FROM transactions WHERE reference = $1 AND user_id = $2"
    )
    .bind(&payload.tx_reference)
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if let Some(row) = existing_row {
        let existing_transaction = TransactionResponse {
            id: row.get("id"),
            reference: row.get("reference"),
            amount: row.get("amount"),
            bank_account_number: payload.bank_account_number,
            bank_code: payload.bank_code,
            bank_name: None,
            recipient_name: payload.recipient_name,
            description: payload.description,
            status: match row.get::<String, _>("status").as_str() {
                "pending" => TransactionStatus::Pending,
                "processing" => TransactionStatus::Processing,
                "completed" => TransactionStatus::Completed,
                "failed" => TransactionStatus::Failed,
                _ => TransactionStatus::Pending,
            },
            paystack_reference: None,
            failure_reason: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };

        return Ok(Json(json!({
            "message": "Transaction already exists (idempotency)",
            "transaction": existing_transaction
        })));
    }

    // Create transaction record
    let transaction_id = Uuid::new_v4();
    let amount_kobo = (payload.amount * 100.0) as u64;

    let row = sqlx::query(
        "INSERT INTO transactions (id, user_id, reference, amount, bank_account_number, bank_code, recipient_name, description, status) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id, reference, amount, status"
    )
    .bind(transaction_id)
    .bind(user_id)
    .bind(&payload.tx_reference)
    .bind(&payload.amount)
    .bind(&payload.bank_account_number)
    .bind(&payload.bank_code)
    .bind(&payload.recipient_name)
    .bind(&payload.description)
    .bind("pending")
    .fetch_one(&db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // For testing purposes, we'll simulate a successful transaction
    // In production, you would integrate with Paystack here
    sqlx::query(
        "UPDATE transactions SET status = 'processing', paystack_reference = $1 WHERE id = $2"
    )
    .bind(&format!("PSK_{}", payload.tx_reference))
    .bind(transaction_id)
    .execute(&db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let response = PayoutResponse {
        transaction_id,
        reference: payload.tx_reference,
        status: TransactionStatus::Pending,
        amount: payload.amount,
        message: "Payout initiated successfully".to_string(),
    };

    Ok(Json(serde_json::to_value(response).unwrap()))
}

pub async fn get_transactions(
    Extension(claims): Extension<Claims>,
    State(db): State<PgPool>,
) -> Result<Json<Value>, StatusCode> {
    let user_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    let rows = sqlx::query(
        "SELECT id, reference, amount, bank_account_number, bank_code, bank_name, recipient_name, description, status, paystack_reference, failure_reason, created_at, updated_at FROM transactions WHERE user_id = $1 ORDER BY created_at DESC"
    )
    .bind(user_id)
    .fetch_all(&db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let transactions: Vec<TransactionResponse> = rows
        .into_iter()
        .map(|row| {
            let status = match row.get::<String, _>("status").as_str() {
                "pending" => TransactionStatus::Pending,
                "processing" => TransactionStatus::Processing,
                "completed" => TransactionStatus::Completed,
                "failed" => TransactionStatus::Failed,
                _ => TransactionStatus::Pending,
            };

            TransactionResponse {
                id: row.get("id"),
                reference: row.get("reference"),
                amount: row.get("amount"),
                bank_account_number: row.get("bank_account_number"),
                bank_code: row.get("bank_code"),
                bank_name: row.get("bank_name"),
                recipient_name: row.get("recipient_name"),
                description: row.get("description"),
                status,
                paystack_reference: row.get("paystack_reference"),
                failure_reason: row.get("failure_reason"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            }
        })
        .collect();

    Ok(Json(serde_json::to_value(transactions).unwrap()))
}

pub async fn get_transaction(
    Extension(claims): Extension<Claims>,
    State(db): State<PgPool>,
    Path(transaction_id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let user_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    let row = sqlx::query(
        "SELECT id, reference, amount, bank_account_number, bank_code, bank_name, recipient_name, description, status, paystack_reference, failure_reason, created_at, updated_at FROM transactions WHERE id = $1 AND user_id = $2"
    )
    .bind(transaction_id)
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    match row {
        Some(row) => {
            let status = match row.get::<String, _>("status").as_str() {
                "pending" => TransactionStatus::Pending,
                "processing" => TransactionStatus::Processing,
                "completed" => TransactionStatus::Completed,
                "failed" => TransactionStatus::Failed,
                _ => TransactionStatus::Pending,
            };

            let transaction = TransactionResponse {
                id: row.get("id"),
                reference: row.get("reference"),
                amount: row.get("amount"),
                bank_account_number: row.get("bank_account_number"),
                bank_code: row.get("bank_code"),
                bank_name: row.get("bank_name"),
                recipient_name: row.get("recipient_name"),
                description: row.get("description"),
                status,
                paystack_reference: row.get("paystack_reference"),
                failure_reason: row.get("failure_reason"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            };

            Ok(Json(serde_json::to_value(transaction).unwrap()))
        }
        None => Ok(Json(json!({
            "error": "Transaction not found"
        }))),
    }
}
