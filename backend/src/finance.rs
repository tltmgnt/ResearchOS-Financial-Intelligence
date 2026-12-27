use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_ROWS: usize = 10_000;
const MAX_AMOUNT_CENTS: i64 = 10_000_000_000;

#[derive(Clone, Debug, Serialize)]
pub struct Transaction {
    pub date: NaiveDate,
    pub description: String,
    pub amount_cents: i64,
    pub category: String,
    pub import_id: i64,
}

#[derive(Deserialize)]
struct CsvRow {
    date: String,
    description: String,
    amount: String,
    #[serde(default)]
    category: String,
}

fn cents(value: &str) -> Result<i64, &'static str> {
    let value = value.trim();
    let (negative, value) = match value.strip_prefix('-') {
        Some(v) => (true, v),
        None => (false, value.strip_prefix('+').unwrap_or(value)),
    };
    let mut parts = value.split('.');
    let whole = parts.next().unwrap_or("");
    let fraction = parts.next().unwrap_or("");
    if whole.is_empty()
        || !whole.bytes().all(|c| c.is_ascii_digit())
        || fraction.len() > 2
        || !fraction.bytes().all(|c| c.is_ascii_digit())
        || parts.next().is_some()
    {
        return Err("amount must be a decimal with at most two fractional digits");
    }
    let whole = whole.parse::<i64>().map_err(|_| "amount is too large")?;
    let fraction = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i64>().unwrap() * 10,
        _ => fraction.parse::<i64>().unwrap(),
    };
    let amount = whole
        .checked_mul(100)
        .and_then(|v| v.checked_add(fraction))
        .filter(|v| *v <= MAX_AMOUNT_CENTS)
        .ok_or("amount is too large")?;
    Ok(if negative { -amount } else { amount })
}

fn categorize(description: &str, amount: i64) -> &'static str {
    let description = description.to_lowercase();
    if amount > 0 {
        "Income"
    } else if ["rent", "mortgage"].iter().any(|s| description.contains(s)) {
        "Housing"
    } else if ["grocery", "supermarket"]
        .iter()
        .any(|s| description.contains(s))
    {
        "Groceries"
    } else if ["electric", "water", "utility", "internet"]
        .iter()
        .any(|s| description.contains(s))
    {
        "Utilities"
    } else if ["insurance"].iter().any(|s| description.contains(s)) {
        "Insurance"
    } else {
        "Other"
    }
}

pub fn parse_csv(input: &[u8]) -> Result<Vec<Transaction>, String> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(input);
    let mut result = Vec::new();
    for (index, row) in reader.deserialize::<CsvRow>().enumerate() {
        if index >= MAX_ROWS {
            return Err(format!("at most {MAX_ROWS} transactions are allowed"));
        }
        let row = row.map_err(|e| format!("row {}: {e}", index + 2))?;
        let date = NaiveDate::parse_from_str(&row.date, "%Y-%m-%d")
            .map_err(|_| format!("row {}: invalid date", index + 2))?;
        let amount_cents = cents(&row.amount).map_err(|e| format!("row {}: {e}", index + 2))?;
        if row.description.is_empty() || row.description.len() > 200 || row.category.len() > 80 {
            return Err(format!(
                "row {}: invalid description or category",
                index + 2
            ));
        }
        let category = if row.category.is_empty() {
            categorize(&row.description, amount_cents).to_owned()
        } else {
            row.category
        };
        result.push(Transaction {
            date,
            description: row.description,
            amount_cents,
            category,
            import_id: 0,
        });
    }
    if result.is_empty() {
        return Err("CSV contains no transactions".into());
    }
    Ok(result)
}

#[derive(Serialize)]
pub struct Recurring {
    pub description: String,
    pub months: usize,
    pub average_cents: i64,
}

#[derive(Serialize)]
pub struct Analysis {
    pub count: usize,
    pub income_cents: i64,
    pub expenses_cents: i64,
    pub net_cents: i64,
    pub gap_cents: i64,
    pub opening_cents: i64,
    pub lowest_balance_cents: i64,
    pub lowest_balance_date: Option<NaiveDate>,
    pub largest_category: Option<String>,
    pub largest_category_share: f64,
    pub concentration_index: f64,
    pub categories: BTreeMap<String, i64>,
    pub recurring: Vec<Recurring>,
    pub governance_status: &'static str,
    pub warnings: Vec<&'static str>,
}

pub fn analyze(rows: &[Transaction], opening_cents: i64) -> Analysis {
    let mut income = 0i64;
    let mut expenses = 0i64;
    let mut categories = BTreeMap::<String, i64>::new();
    let mut groups = BTreeMap::<String, (BTreeSet<(i32, u32)>, i64, i64)>::new();
    let mut by_date = BTreeMap::<NaiveDate, i64>::new();
    for row in rows {
        *by_date.entry(row.date).or_default() += row.amount_cents;
        if row.amount_cents > 0 {
            income += row.amount_cents;
        } else if row.amount_cents < 0 {
            let amount = -row.amount_cents;
            expenses += amount;
            *categories.entry(row.category.clone()).or_default() += amount;
            let group = groups
                .entry(row.description.trim().to_lowercase())
                .or_default();
            group.0.insert((row.date.year(), row.date.month()));
            group.1 += amount;
            group.2 += 1;
        }
    }
    let mut balance = opening_cents;
    let mut lowest = balance;
    let mut lowest_date = None;
    for (date, amount) in by_date {
        balance += amount;
        if balance < lowest {
            lowest = balance;
            lowest_date = Some(date);
        }
    }
    let largest = categories.iter().max_by_key(|(_, value)| *value);
    let largest_share = largest.map_or(0.0, |(_, value)| *value as f64 / expenses as f64);
    let concentration_index = if expenses == 0 {
        0.0
    } else {
        categories
            .values()
            .map(|value| (*value as f64 / expenses as f64).powi(2))
            .sum()
    };
    let recurring = groups
        .into_iter()
        .filter_map(|(description, (months, total, count))| {
            (months.len() >= 3).then_some(Recurring {
                description,
                months: months.len(),
                average_cents: total / count,
            })
        })
        .collect();
    let mut warnings = Vec::new();
    if rows.is_empty() {
        warnings.push("No transactions have been imported.");
    }
    if expenses > income {
        warnings.push("Observed expenses exceed observed income.");
    }
    if lowest < 0 {
        warnings.push("Observed cash balance falls below zero.");
    }
    if largest_share > 0.5 {
        warnings.push("More than half of spending is concentrated in one category.");
    }
    Analysis {
        count: rows.len(),
        income_cents: income,
        expenses_cents: expenses,
        net_cents: income - expenses,
        gap_cents: (expenses - income).max(0),
        opening_cents,
        lowest_balance_cents: lowest,
        lowest_balance_date: lowest_date,
        largest_category: largest.map(|(name, _)| name.clone()),
        largest_category_share: largest_share,
        concentration_index,
        categories,
        recurring,
        governance_status: if warnings.is_empty() {
            "review"
        } else {
            "attention"
        },
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_uses_exact_cents_and_rejects_bad_rows() {
        let rows = parse_csv(b"date,description,amount\n2025-01-01,Rent,-12.30\n").unwrap();
        assert_eq!(rows[0].amount_cents, -1230);
        assert_eq!(rows[0].category, "Housing");
        assert!(parse_csv(b"date,description,amount\n2025-02-30,x,1\n").is_err());
        assert!(parse_csv(b"date,description,amount\n2025-01-01,x,1.001\n").is_err());
        assert!(
            parse_csv(b"date,description,amount\n2025-01-01,x,999999999999999999999\n").is_err()
        );
    }

    #[test]
    fn analysis_tracks_timing_concentration_and_recurring() {
        let rows = parse_csv(b"date,description,amount\n2025-01-01,Salary,100.00\n2025-01-02,Rent,-80.00\n2025-02-02,Rent,-80.00\n2025-03-02,Rent,-80.00\n").unwrap();
        let report = analyze(&rows, 0);
        assert_eq!(report.gap_cents, 14000);
        assert_eq!(report.lowest_balance_cents, -14000);
        assert_eq!(report.recurring.len(), 1);
        assert_eq!(report.recurring[0].months, 3);
        assert_eq!(report.concentration_index, 1.0);
        assert_eq!(report.governance_status, "attention");
    }

    #[test]
    fn same_day_movements_are_aggregated_and_empty_data_is_not_approved() {
        let rows =
            parse_csv(b"date,description,amount\n2025-01-01,rent,-100\n2025-01-01,salary,100\n")
                .unwrap();
        assert_eq!(analyze(&rows, 0).lowest_balance_cents, 0);
        assert_eq!(analyze(&[], 0).governance_status, "attention");
    }
}
