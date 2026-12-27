use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transaction {
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    pub posted_at: NaiveDate,
    pub merchant: String,
    #[serde(default)]
    pub category: String,
    pub amount: Decimal,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default = "default_source")]
    pub source: String,
}
fn default_currency() -> String { "USD".into() }
fn default_source() -> String { "manual".into() }

#[derive(Clone)]
pub struct AppState {
    pub transactions: Arc<RwLock<Vec<Transaction>>>,
}

#[derive(Debug, Deserialize)]
pub struct ScenarioRequest {
    pub monthly_income: Decimal,
    pub monthly_expenses: Decimal,
    #[serde(default)]
    pub monthly_expense_reduction: Decimal,
    #[serde(default = "default_months")]
    pub months: u32,
}
fn default_months() -> u32 { 12 }
