use crate::models::{PaystackWebhookEvent, WebhookResponse};
use crate::paystack::PaystackClient;
use axum::{
    extract::State,
    http::StatusCode,
    response::Json,
};
use serde_json::{json, Value};
use sqlx::PgPool;

pub async fn handle_paystack_webhook(
    State(db): State<PgPool>,
    headers: axum::http::HeaderMap,
    body: String,
) -> Result<Json<Value>, StatusCode> {
    // Verify webhook signature
    let signature = headers
        .get("x-paystack-signature")
        .and_then(|h| h.to_str().ok())
        .ok_or(StatusCode::BAD_REQUEST)?;

    let paystack_client = PaystackClient::new();
    
    if !paystack_client.verify_webhook_signature(&body, signature) {
        return Ok(Json(json!({
            "error": "Invalid webhook signature"
        })));
    }

    // Parse webhook event
    let webhook_event = match paystack_client.parse_webhook_event(&body) {
        Ok(event) => event,
        Err(_) => {
            return Ok(Json(json!({
                "error": "Invalid webhook payload"
            })));
        }
    };

    // Handle transfer events
    if webhook_event.event == "transfer.success" || webhook_event.event == "transfer.failed" {
        let status = match webhook_event.data.status.as_str() {
            "success" => "completed",
            "failed" => "failed",
            _ => "processing",
        };

        let failure_reason = if webhook_event.event == "transfer.failed" {
            webhook_event.data.reason
        } else {
            None
        };

        // Update transaction status in database
        let result = sqlx::query(
            "UPDATE transactions SET status = $1, failure_reason = $2, updated_at = NOW() WHERE paystack_reference = $3"
        )
        .bind(status)
        .bind(&failure_reason)
        .bind(&webhook_event.data.reference)
        .execute(&db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        if result.rows_affected() == 0 {
            return Ok(Json(json!({
                "error": "Transaction not found"
            })));
        }

        let response = WebhookResponse {
            status: "success".to_string(),
            message: "Webhook processed successfully".to_string(),
        };

        return Ok(Json(serde_json::to_value(response).unwrap()));
    }

    // Handle other events if needed
    let response = WebhookResponse {
        status: "ignored".to_string(),
        message: "Event type not handled".to_string(),
    };

    Ok(Json(serde_json::to_value(response).unwrap()))
}
