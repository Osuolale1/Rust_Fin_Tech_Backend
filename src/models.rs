use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
// Using f64 for amounts to avoid SQLx compatibility issues

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub password_hash: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "transaction_status", rename_all = "lowercase")]
pub enum TransactionStatus {
    Pending,
    Processing,
    Completed,
    Failed,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Transaction {
    pub id: Uuid,
    pub user_id: Uuid,
    pub reference: String,
    pub amount: f64,
    pub bank_account_number: String,
    pub bank_code: String,
    pub bank_name: Option<String>,
    pub recipient_name: Option<String>,
    pub description: Option<String>,
    pub status: TransactionStatus,
    pub paystack_transfer_code: Option<String>,
    pub paystack_reference: Option<String>,
    pub failure_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// Authentication models
#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user: UserResponse,
}

#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub created_at: DateTime<Utc>,
}

impl From<User> for UserResponse {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            username: user.username,
            email: user.email,
            created_at: user.created_at,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String, // user id
    pub username: String,
    pub exp: usize,
}

// Transaction models
#[derive(Debug, Deserialize)]
pub struct PayoutRequest {
    pub amount: f64,
    pub bank_account_number: String,
    pub bank_code: String,
    pub recipient_name: Option<String>,
    pub description: Option<String>,
    pub tx_reference: String, // For idempotency
}

#[derive(Debug, Serialize)]
pub struct PayoutResponse {
    pub transaction_id: Uuid,
    pub reference: String,
    pub status: TransactionStatus,
    pub amount: f64,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct TransactionResponse {
    pub id: Uuid,
    pub reference: String,
    pub amount: f64,
    pub bank_account_number: String,
    pub bank_code: String,
    pub bank_name: Option<String>,
    pub recipient_name: Option<String>,
    pub description: Option<String>,
    pub status: TransactionStatus,
    pub paystack_reference: Option<String>,
    pub failure_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Transaction> for TransactionResponse {
    fn from(transaction: Transaction) -> Self {
        Self {
            id: transaction.id,
            reference: transaction.reference,
            amount: transaction.amount,
            bank_account_number: transaction.bank_account_number,
            bank_code: transaction.bank_code,
            bank_name: transaction.bank_name,
            recipient_name: transaction.recipient_name,
            description: transaction.description,
            status: transaction.status,
            paystack_reference: transaction.paystack_reference,
            failure_reason: transaction.failure_reason,
            created_at: transaction.created_at,
            updated_at: transaction.updated_at,
        }
    }
}

// Paystack API models
#[derive(Debug, Serialize)]
pub struct PaystackTransferRequest {
    pub source: String,
    pub amount: u64, // Amount in kobo (smallest currency unit)
    pub recipient: String,
    pub reason: String,
    pub reference: String,
}

#[derive(Debug, Deserialize)]
pub struct PaystackTransferResponse {
    pub status: bool,
    pub message: String,
    pub data: Option<PaystackTransferData>,
}

#[derive(Debug, Deserialize)]
pub struct PaystackTransferData {
    pub transfer_code: String,
    pub reference: String,
    pub amount: u64,
    pub status: String,
    pub created_at: String,
}

// Webhook models
#[derive(Debug, Deserialize)]
pub struct PaystackWebhookEvent {
    pub event: String,
    pub data: PaystackWebhookData,
}

#[derive(Debug, Deserialize)]
pub struct PaystackWebhookData {
    pub transfer_code: String,
    pub reference: String,
    pub amount: u64,
    pub status: String,
    pub reason: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct WebhookResponse {
    pub status: String,
    pub message: String,
}
