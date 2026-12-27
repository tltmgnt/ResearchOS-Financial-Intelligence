use crate::models::{ScenarioRequest, Transaction};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum ServiceError {
    #[error("CSV must include date, description, and amount columns")]
    MissingColumns,
    #[error("invalid date on CSV row {0}; expected YYYY-MM-DD")]
    InvalidDate(usize),
    #[error("invalid amount on CSV row {0}")]
    InvalidAmount(usize),
    #[error("scenario values must be non-negative and months must be between 1 and 120")]
    InvalidScenario,
}

pub fn categorize(merchant: &str, supplied: &str) -> String {
    if !supplied.trim().is_empty() { return supplied.trim().to_string(); }
    let m = merchant.to_lowercase();
    if ["market", "grocery", "whole foods", "trader joe"].iter().any(|x| m.contains(x)) { "Groceries".into() }
    else if ["uber", "lyft", "gas", "fuel", "transit"].iter().any(|x| m.contains(x)) { "Transport".into() }
    else if ["netflix", "spotify", "hulu", "subscription"].iter().any(|x| m.contains(x)) { "Subscriptions".into() }
    else if ["rent", "mortgage", "property"].iter().any(|x| m.contains(x)) { "Housing".into() }
    else if ["electric", "water", "utility", "internet"].iter().any(|x| m.contains(x)) { "Utilities".into() }
    else { "Uncategorized".into() }
}

pub fn import_csv(input: &str) -> Result<Vec<Transaction>, ServiceError> {
    let mut reader = csv::ReaderBuilder::new().trim(csv::Trim::All).from_reader(input.as_bytes());
    let headers = reader.headers().map_err(|_| ServiceError::MissingColumns)?.clone();
    let find = |names: &[&str]| headers.iter().position(|h| names.iter().any(|n| h.eq_ignore_ascii_case(n)));
    let date_i = find(&["date", "posted_at"]).ok_or(ServiceError::MissingColumns)?;
    let desc_i = find(&["description", "merchant", "name"]).ok_or(ServiceError::MissingColumns)?;
    let amount_i = find(&["amount"]).ok_or(ServiceError::MissingColumns)?;
    let category_i = find(&["category"]);
    let currency_i = find(&["currency"]);
    let mut output = Vec::new();
    for (idx, row) in reader.records().enumerate() {
        let row_num = idx + 2;
        let row = row.map_err(|_| ServiceError::MissingColumns)?;
        let date = NaiveDate::parse_from_str(row.get(date_i).unwrap_or(""), "%Y-%m-%d").map_err(|_| ServiceError::InvalidDate(row_num))?;
        let merchant = row.get(desc_i).unwrap_or("").to_string();
        let amount = Decimal::from_str_exact(row.get(amount_i).unwrap_or("")).map_err(|_| ServiceError::InvalidAmount(row_num))?;
        let supplied = category_i.and_then(|i| row.get(i)).unwrap_or("");
        let currency = currency_i.and_then(|i| row.get(i)).filter(|s| s.len() == 3).unwrap_or("USD");
        output.push(Transaction { id: Uuid::new_v4(), posted_at: date, category: categorize(&merchant, supplied), merchant, amount, currency: currency.to_uppercase(), source: "csv".into() });
    }
    Ok(output)
}

pub fn analyze(transactions: &[Transaction]) -> Value {
    let income: Decimal = transactions.iter().filter(|t| t.amount > Decimal::ZERO).map(|t| t.amount).sum();
    let expenses: Decimal = transactions.iter().filter(|t| t.amount < Decimal::ZERO).map(|t| -t.amount).sum();
    let net = income - expenses;
    let mut categories: BTreeMap<String, Decimal> = BTreeMap::new();
    for tx in transactions.iter().filter(|t| t.amount < Decimal::ZERO) {
        *categories.entry(tx.category.clone()).or_insert(Decimal::ZERO) += -tx.amount;
    }
    let category_spend: Vec<Value> = categories.into_iter().map(|(category, amount)| json!({"category":category,"spend":amount})).collect();
    let evidence_id = Uuid::new_v4();
    json!({
        "transaction_count": transactions.len(),
        "currency": "USD",
        "income": income,
        "expenses": expenses,
        "net": net,
        "savings_rate": if income > Decimal::ZERO { json!((net / income) * Decimal::from(100)) } else { Value::Null },
        "category_spend": category_spend,
        "analysis": {
            "tga_omega": {"status":"computed","gap":"income_minus_expenses","value":net,"interpretation":"Positive net indicates recorded inflows exceed recorded outflows in this imported dataset."},
            "dti_omega": {"status":"computed","temporal_coverage_days": transaction_span(transactions)},
            "hedgeops_omega": {"status":"baseline","note":"Risk scoring requires verified balances, liabilities, and income continuity data."},
            "tect_omega": {"state":"SUPPORTED_FOR_ARITHMETIC_ONLY","scope":"Derived only from supplied transaction records; not an individualized financial recommendation."}
        },
        "evidence": {"id":evidence_id,"method":"deterministic_ledger_aggregation_v1","input_records":transactions.len(),"reproducible":true}
    })
}
fn transaction_span(txs: &[Transaction]) -> i64 {
    match (txs.iter().map(|t| t.posted_at).min(), txs.iter().map(|t| t.posted_at).max()) {
        (Some(a), Some(b)) => (b - a).num_days() + 1,
        _ => 0
    }
}
pub fn run_scenario(req: ScenarioRequest) -> Result<Value, ServiceError> {
    if req.monthly_income < Decimal::ZERO || req.monthly_expenses < Decimal::ZERO || req.monthly_expense_reduction < Decimal::ZERO || req.monthly_expense_reduction > req.monthly_expenses || !(1..=120).contains(&req.months) { return Err(ServiceError::InvalidScenario); }
    let baseline = req.monthly_income - req.monthly_expenses;
    let improved = req.monthly_income - (req.monthly_expenses - req.monthly_expense_reduction);
    let cumulative = improved * Decimal::from(req.months);
    Ok(json!({
        "baseline_monthly_net":baseline,
        "scenario_monthly_net":improved,
        "monthly_improvement":req.monthly_expense_reduction,
        "months":req.months,
        "projected_cumulative_net":cumulative,
        "assumptions":["Income and expenses remain constant each month.","Expense reduction is achieved immediately and maintained.","Taxes, interest, inflation, fees, and behavioral effects are excluded."],
        "tect_state":"PROPOSED_SCENARIO_NOT_A_FORECAST"
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn categorizes_subscriptions() { assert_eq!(categorize("Netflix monthly",""), "Subscriptions"); }
    #[test] fn aggregates_signed_amounts() {
        let txs = vec![
            Transaction { id:Uuid::new_v4(), posted_at:NaiveDate::from_ymd_opt(2025,1,1).unwrap(), merchant:"Salary".into(), category:"Income".into(), amount:Decimal::from(3000), currency:"USD".into(), source:"test".into() },
            Transaction { id:Uuid::new_v4(), posted_at:NaiveDate::from_ymd_opt(2025,1,2).unwrap(), merchant:"Rent".into(), category:"Housing".into(), amount:Decimal::from(-1200), currency:"USD".into(), source:"test".into() }
        ];
        let result = analyze(&txs);
        assert_eq!(result["income"], "3000");
        assert_eq!(result["expenses"], "1200");
        assert_eq!(result["net"], "1800");
    }
    #[test] fn scenario_rejects_reduction_above_expenses() {
        let req = ScenarioRequest { monthly_income:Decimal::from(3000), monthly_expenses:Decimal::from(1000), monthly_expense_reduction:Decimal::from(1500), months:12 };
        assert!(run_scenario(req).is_err());
    }
}
