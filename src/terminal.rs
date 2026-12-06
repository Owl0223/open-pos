//! Card terminal integration.
//!
//! A terminal payment is taken *before* the sale is written: the till asks the
//! server to start a payment, polls its status while the customer taps their
//! card, and only submits the checkout once the payment is approved. Checkout
//! then links the approved payment to the sale (and refuses to reuse it).
//!
//! Providers:
//! - `simulator`: built in, approves after a few seconds. Amounts ending in
//!   .13 are declined, so both paths can be demoed without hardware.
//! - `stripe`: Stripe Terminal's server-driven integration (WisePOS E,
//!   Stripe Reader S700). Pure HTTPS from this server to Stripe; the reader
//!   talks to Stripe directly. Works with Stripe's simulated readers in test mode.

use std::{sync::OnceLock, time::Duration};

use serde_json::Value;

use crate::{AppState, api::settings::Settings};

pub enum Provider {
    Simulator,
    Stripe(Stripe),
}

pub struct Stripe {
    key: String,
    reader: String,
    /// Test mode only: auto-present a test card on a simulated reader.
    simulated: bool,
}

impl Provider {
    pub fn configure(
        name: &str,
        reader: Option<&str>,
        simulated: bool,
        st: &Settings,
    ) -> Result<Provider, String> {
        match name {
            "simulator" => Ok(Provider::Simulator),
            "stripe" => {
                let key = st.get("stripe_secret_key").cloned().unwrap_or_default();
                if !key.starts_with("sk_") && !key.starts_with("rk_") {
                    return Err("Add a Stripe secret key in Settings → Payments".into());
                }
                let reader = reader.unwrap_or("").trim().to_string();
                if reader.is_empty()
                    || !reader
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    return Err(
                        "Set this till's Stripe reader ID (tmr_…) in Settings → Hardware".into(),
                    );
                }
                if simulated && !key.contains("_test_") {
                    return Err("Simulated card presentment only works with a test-mode key".into());
                }
                Ok(Provider::Stripe(Stripe {
                    key,
                    reader,
                    simulated,
                }))
            }
            _ => Err("This till has no card terminal configured".into()),
        }
    }

    /// Refunds only need the account credentials, not a reader.
    pub fn for_refund(name: &str, st: &Settings) -> Result<Provider, String> {
        match name {
            "simulator" => Ok(Provider::Simulator),
            "stripe" => {
                let key = st.get("stripe_secret_key").cloned().unwrap_or_default();
                if key.is_empty() {
                    return Err("Stripe secret key is not set".into());
                }
                Ok(Provider::Stripe(Stripe {
                    key,
                    reader: String::new(),
                    simulated: false,
                }))
            }
            other => Err(format!("Unknown provider {other}")),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Provider::Simulator => "simulator",
            Provider::Stripe(_) => "stripe",
        }
    }

    pub async fn refund(&self, provider_ref: &str, amount: i64) -> Result<(), String> {
        match self {
            Provider::Simulator => Ok(()),
            Provider::Stripe(s) => s
                .post(
                    "/v1/refunds",
                    &[
                        ("payment_intent", provider_ref),
                        ("amount", &amount.to_string()),
                    ],
                )
                .await
                .map(|_| ()),
        }
    }

    /// Best-effort cancel of an in-flight payment.
    pub async fn cancel(&self, provider_ref: Option<&str>) {
        if let Provider::Stripe(s) = self {
            let _ = s
                .post(
                    &format!("/v1/terminal/readers/{}/cancel_action", s.reader),
                    &[],
                )
                .await;
            if let Some(pi) = provider_ref {
                let _ = s
                    .post(&format!("/v1/payment_intents/{pi}/cancel"), &[])
                    .await;
            }
        }
    }
}

async fn set_status(
    state: &AppState,
    id: i64,
    status: &str,
    message: Option<&str>,
    provider_ref: Option<&str>,
) {
    let _ = sqlx::query(
        "UPDATE terminal_payments SET status = ?, message = COALESCE(?, message),
         provider_ref = COALESCE(?, provider_ref), updated_at = CURRENT_TIMESTAMP
         WHERE id = ? AND status = 'pending'",
    )
    .bind(status)
    .bind(message)
    .bind(provider_ref)
    .bind(id)
    .execute(&state.wdb)
    .await;
}

async fn still_pending(state: &AppState, id: i64) -> bool {
    sqlx::query_scalar::<_, String>("SELECT status FROM terminal_payments WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten()
        .is_some_and(|s| s == "pending")
}

/// Drive a payment to a final state in the background.
pub async fn run(state: AppState, id: i64, provider: Provider, amount: i64, currency: String) {
    match provider {
        Provider::Simulator => {
            tokio::time::sleep(Duration::from_millis(3500)).await;
            if amount % 100 == 13 {
                set_status(
                    &state,
                    id,
                    "declined",
                    Some("Card declined (simulator)"),
                    None,
                )
                .await;
            } else {
                set_status(
                    &state,
                    id,
                    "approved",
                    Some("Approved (simulator)"),
                    Some(&format!("sim_{id}")),
                )
                .await;
            }
        }
        Provider::Stripe(s) => {
            if let Err(e) = s.run(&state, id, amount, &currency).await {
                set_status(&state, id, "error", Some(&e), None).await;
            }
        }
    }
}

impl Stripe {
    async fn run(
        &self,
        state: &AppState,
        id: i64,
        amount: i64,
        currency: &str,
    ) -> Result<(), String> {
        let pi = self
            .post(
                "/v1/payment_intents",
                &[
                    ("amount", &amount.to_string()),
                    ("currency", &currency.to_ascii_lowercase()),
                    ("payment_method_types[]", "card_present"),
                    ("capture_method", "manual"),
                    ("description", &format!("RunicDevs Open POS payment #{id}")),
                    ("metadata[open_pos_payment]", &id.to_string()),
                ],
            )
            .await?;
        let pi_id = pi["id"]
            .as_str()
            .ok_or("Stripe did not return a PaymentIntent id")?
            .to_string();
        set_status(state, id, "pending", None, Some(&pi_id)).await;

        self.post(
            &format!(
                "/v1/terminal/readers/{}/process_payment_intent",
                self.reader
            ),
            &[("payment_intent", &pi_id)],
        )
        .await?;
        if self.simulated {
            self.post(
                &format!(
                    "/v1/test_helpers/terminal/readers/{}/present_payment_method",
                    self.reader
                ),
                &[],
            )
            .await?;
        }

        for _ in 0..180 {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if !still_pending(state, id).await {
                return Ok(()); // cancelled from the till
            }
            let reader = self
                .get(&format!("/v1/terminal/readers/{}", self.reader))
                .await?;
            let action = &reader["action"];
            let ours =
                action["process_payment_intent"]["payment_intent"].as_str() == Some(pi_id.as_str());
            if ours && action["status"] == "failed" {
                let msg = action["failure_message"]
                    .as_str()
                    .unwrap_or("Payment failed on the reader");
                set_status(state, id, "declined", Some(msg), None).await;
                return Ok(());
            }
            let pi = self.get(&format!("/v1/payment_intents/{pi_id}")).await?;
            match pi["status"].as_str() {
                Some("requires_capture") => {
                    self.post(&format!("/v1/payment_intents/{pi_id}/capture"), &[])
                        .await?;
                    set_status(state, id, "approved", Some("Approved"), None).await;
                    return Ok(());
                }
                Some("succeeded") => {
                    set_status(state, id, "approved", Some("Approved"), None).await;
                    return Ok(());
                }
                Some("canceled") => {
                    set_status(
                        state,
                        id,
                        "cancelled",
                        Some("Cancelled on the reader"),
                        None,
                    )
                    .await;
                    return Ok(());
                }
                _ => {}
            }
        }
        self.post(
            &format!("/v1/terminal/readers/{}/cancel_action", self.reader),
            &[],
        )
        .await
        .ok();
        Err("Timed out waiting for the card".into())
    }

    async fn post(&self, path: &str, params: &[(&str, &str)]) -> Result<Value, String> {
        let res = client()
            .post(format!("https://api.stripe.com{path}"))
            .bearer_auth(&self.key)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(form(params))
            .send()
            .await
            .map_err(|e| format!("Cannot reach Stripe: {e}"))?;
        stripe_json(res).await
    }

    async fn get(&self, path: &str) -> Result<Value, String> {
        let res = client()
            .get(format!("https://api.stripe.com{path}"))
            .bearer_auth(&self.key)
            .send()
            .await
            .map_err(|e| format!("Cannot reach Stripe: {e}"))?;
        stripe_json(res).await
    }
}

async fn stripe_json(res: reqwest::Response) -> Result<Value, String> {
    let ok = res.status().is_success();
    let v: Value = res
        .json()
        .await
        .map_err(|e| format!("Bad response from Stripe: {e}"))?;
    if ok {
        Ok(v)
    } else {
        Err(v["error"]["message"]
            .as_str()
            .unwrap_or("Stripe request failed")
            .to_string())
    }
}

fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent(concat!("runicdevs-open-pos/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("http client")
    })
}

fn form(params: &[(&str, &str)]) -> String {
    fn enc(s: &str) -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    (b as char).to_string()
                }
                b' ' => "+".into(),
                _ => format!("%{b:02X}"),
            })
            .collect()
    }
    params
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect::<Vec<_>>()
        .join("&")
}

#[cfg(test)]
mod tests {
    #[test]
    fn form_encoding() {
        assert_eq!(
            super::form(&[
                ("payment_method_types[]", "card_present"),
                ("description", "a b&c")
            ]),
            "payment_method_types%5B%5D=card_present&description=a+b%26c"
        );
    }
}
