# ResearchOS Ω

A **single-user, local-only MVP** for evidence-led financial exploration. A Rust API stores transactions in PostgreSQL, computes financial indicators and serves a React/TypeScript dashboard. Lean 4 proves elementary properties of an abstract gap model.

This is not financial advice, an audited accounting system, a trading or hedging engine, or a production security boundary. The Ω names below denote the explicitly defined MVP calculations; they do not imply an external standard or validated methodology. All decisions require human review.

## Run with Docker

Install Docker Engine and Compose, then from the repository root:

```sh
export POSTGRES_PASSWORD="$(openssl rand -hex 24)"
docker compose up --build
```

Open <http://127.0.0.1:8080>. Keep the same password when restarting: PostgreSQL initializes it only when the named volume is first created. Use a strong **alphanumeric** password because it is interpolated into a database URL. `docker compose down` stops the services without deleting data; `docker compose down -v` **permanently deletes** the database. Back up the volume before upgrades or deletion.

The UI port is published on loopback only; the database and API have no published ports. The password is visible to users with Docker access. Do not expose this deployment to untrusted users or the internet.

## Run locally

Requirements: PostgreSQL 16, Rust/Cargo 1.100 or later, Node.js 24 and npm. Create an empty PostgreSQL database and user, set `DB_USER` and `DB_PASSWORD_URLENCODED` to the URL-encoded credentials, then set `DATABASE_URL` as below. The database user needs permission to create tables. In separate terminals:

```sh
export DATABASE_URL="postgresql://${DB_USER}:${DB_PASSWORD_URLENCODED}@127.0.0.1:5432/researchos"
cargo run --manifest-path backend/Cargo.toml --locked
```

```sh
npm ci --prefix frontend
npm run dev --prefix frontend
```

Open <http://127.0.0.1:5173>. Vite proxies `/api` to the backend at `127.0.0.1:3000`. The backend creates its tables at startup. Its `LISTEN_ADDR` defaults to loopback; do not make it public. Use the same hostname consistently for the UI and requests.

## Import

Choose a UTF-8 CSV with a header. Dates are `YYYY-MM-DD`; amounts are decimal units with at most two fractional digits, positive for income and negative for expenses. No currency conversion is performed; import only one currency.

```csv
date,description,amount,category
2025-01-01,Salary,3000.00,Income
2025-01-02,Rent,-1200.00,Housing
2025-01-03,Supermarket,-75.25,
```

`category` is optional. When blank, simple description keywords classify housing, groceries, utilities and insurance; positive amounts are income, and unmatched expenses are Other. A supplied category overrides this classification. Review the results: categorization is not machine learning and may be wrong. The import is atomic: invalid rows reject the entire file. The limit is 1 MiB per request, 10,000 transactions total, 200 bytes per description, 80 bytes per category, and 100,000,000 currency units per transaction. An identical file cannot be imported twice, but transactions repeated in different files are **not** deduplicated.

Each import stores a SHA-256 hash of the exact uploaded bytes, timestamp and row count; each transaction references its import. The original file is not retained. The hash identifies bytes, not their authenticity, and database records are not tamper-evident or immutable. Preserve original evidence separately.

## Indicators and assumptions

All monetary operations use integer cents. Periods are the full imported dataset; no automatic date filtering or annualization is performed.

* **TGA-Ω:** income is the sum of positive amounts, expenses the absolute sum of negative amounts, net = income − expenses, and gap = max(expenses − income, 0). Transfers and refunds are not automatically distinguished.
* **DTI-Ω:** starting with a user-entered opening balance, sum transactions by date and report the minimum end-of-day balance, including the opening balance. Same-day order is unknown. This is historical timing, not a forward forecast; the opening balance must correspond to the day before the earliest imported transaction.
* **HedgeOps-Ω:** aggregate expenses by category; show the largest category share and the Herfindahl concentration index (sum of squared category shares, between 0 and 1). This measures spending concentration, not investment risk or an actual hedge. Recurring candidates have the same case-insensitive, trimmed description in at least three distinct calendar months; their displayed average is across all matching expense transactions. This heuristic does not establish regularity or future obligations.
* **Scenarios:** apply integer percentage changes from −100% to +100% to aggregate income and expenses, truncating fractional cents. Scenarios are not saved and do not modify transactions or model timing.
* **TECT-Ω:** flags no data, a positive gap, a negative minimum balance, or a category exceeding 50% of expenses. `attention` means at least one flag; `review` means none. Neither is an approval or a substitute for governance controls.

## API

All endpoints are same-origin and local-only. Responses use JSON except health and errors. Amount fields suffixed `_cents` are integers.

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/api/health` | Liveness |
| POST | `/api/imports` | Raw CSV body, `Content-Type: text/csv` |
| GET | `/api/imports` | Evidence metadata |
| GET | `/api/transactions` | Transactions and import references |
| GET | `/api/analysis?opening_cents=0` | Indicators and governance flags |
| POST | `/api/scenario` | JSON: `{"income_change_percent": 10, "expense_change_percent": -5}` |

Duplicate files return 409, invalid input 400, incorrect CSV content type 415, and oversize bodies 413. Internal database errors are not returned to clients.

## Verification

```sh
cargo fmt --manifest-path backend/Cargo.toml -- --check
cargo clippy --manifest-path backend/Cargo.toml --locked -- -D warnings
cargo test --manifest-path backend/Cargo.toml --locked
npm ci --prefix frontend && npm run build --prefix frontend
(cd formal && lean ResearchOS.lean)
```

Use Lean 4.19.0 (specified in `formal/lean-toolchain`). The Lean proofs establish non-negativity, zero gap when income covers expenses, and the shortfall identity for a mathematical natural-number model. They do **not** verify the Rust implementation, database, overflow behavior, or any broader financial claims.

For the API integration test, start the backend with a **fresh, disposable empty database** and run `python3 backend/tests/api_test.py`. The test writes transactions. CI runs these checks and builds the container images.

## Security and limitations

This MVP has **no authentication, authorization, encryption at rest, multi-user isolation, backup management, audit trail, data deletion UI, or key management**. Anyone with local or Docker access can read or alter financial data. Loopback binding, same-origin/localhost host checks, request-size limits, parameterized SQL, transaction limits, output escaping, and basic HTTP security headers reduce accidental exposure but do not protect against a hostile local user or compromised browser. Do not enter real sensitive data unless the host, database and backups are appropriately protected. Use an authenticated, TLS-terminating deployment and a proper threat model before any remote or multi-user use.
