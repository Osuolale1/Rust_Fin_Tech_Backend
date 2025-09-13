use crate::models::{
    PaystackTransferRequest, PaystackTransferResponse, PaystackWebhookEvent,
};
use anyhow::Result;
use reqwest::Client;
use std::env;

pub struct PaystackClient {
    client: Client,
    secret_key: String,
    base_url: String,
}

impl PaystackClient {
    pub fn new() -> Self {
        let secret_key = env::var("PAYSTACK_SECRET_KEY")
            .expect("PAYSTACK_SECRET_KEY must be set");
        let base_url = env::var("PAYSTACK_BASE_URL")
            .unwrap_or_else(|_| "https://api.paystack.co".to_string());

        Self {
            client: Client::new(),
            secret_key,
            base_url,
        }
    }

    pub async fn initiate_transfer(&self, request: PaystackTransferRequest) -> Result<PaystackTransferResponse> {
        let url = format!("{}/transfer", self.base_url);
        
        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.secret_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await?;

        let transfer_response: PaystackTransferResponse = response.json().await?;
        Ok(transfer_response)
    }

    pub fn verify_webhook_signature(&self, payload: &str, signature: &str) -> bool {
        let secret = env::var("PAYSTACK_WEBHOOK_SECRET")
            .expect("PAYSTACK_WEBHOOK_SECRET must be set");
        
        use sha2::Sha512;
        use hmac::{Hmac, Mac};
        
        type HmacSha512 = Hmac<Sha512>;
        
        let mut mac = HmacSha512::new_from_slice(secret.as_bytes())
            .expect("HMAC can take key of any size");
        
        mac.update(payload.as_bytes());
        let result = mac.finalize();
        let expected_signature = format!("sha512={}", hex::encode(result.into_bytes()));
        
        signature == expected_signature
    }

    pub fn parse_webhook_event(&self, payload: &str) -> Result<PaystackWebhookEvent> {
        let event: PaystackWebhookEvent = serde_json::from_str(payload)?;
        Ok(event)
    }
}

impl Default for PaystackClient {
    fn default() -> Self {
        Self::new()
    }
}
