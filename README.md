# ResearchOS Ω — Financial Intelligence

Independent, evidence-governed financial intelligence. This is an early runnable MVP, not an affiliated Rocket Money product and not a production financial adviser.

## Implemented in this MVP
- Rust/Axum HTTP API with typed transaction records and exact decimal arithmetic.
- Manual transaction entry and user-initiated CSV import.
- Deterministic merchant categorization; supplied categories take precedence.
- Signed-ledger aggregation (positive inflows, negative outflows).
- TGA-Ω recorded inflow/outflow gap; DTI-Ω observed date coverage; scoped TECT-Ω evidence statement.
- Scenario calculator with validation, explicit assumptions, and non-forecast labeling.
- React/Vite dashboard scaffold, Dockerfile, and GitHub Actions CI.

**Current limitation:** the ledger is process-memory only. Restarting the API clears records. Authentication, durable storage, bank connectivity, tenant isolation, and production security controls are not yet implemented. Do not expose this MVP publicly or use sensitive financial records.

## Quick start
Requirements: stable Rust and Node.js 20+ (frontend optional).

```bash
cargo fmt --all
cargo test
cargo run
```

API listens on `127.0.0.1:8080`. Set `BIND_ADDR=0.0.0.0:8080` for a container.

```bash
curl http://127.0.0.1:8080/health
curl http://127.0.0.1:8080/api/v1/analysis/summary
```

Frontend:
```bash
cd frontend
npm install
npm run dev
```
Set `VITE_API_URL` if the API is not at `http://127.0.0.1:8080`.

## API reference

- `GET /health` — health response.
- `GET /api/v1/transactions` — current in-memory ledger.
- `POST /api/v1/transactions` — JSON transaction: `posted_at` (YYYY-MM-DD), `merchant`, `amount`, optional `category`, `currency`, `source`. Positive amount = inflow; negative = outflow.
- `POST /api/v1/import/csv` — raw CSV with `Content-Type: text/csv`. Required headers: `date,description,amount`; optional `category,currency`.
- `GET /api/v1/analysis/summary` — totals, category spend, savings rate when computable, data span, method and evidence identifier.
- `POST /api/v1/scenarios` — `monthly_income`, `monthly_expenses`, optional `monthly_expense_reduction`, optional `months` (1–120). Returns arithmetic what-if and assumptions, not a forecast.

CSV example:
```csv
date,description,amount,category,currency
2026-01-01,Salary,4200,Income,USD
2026-01-02,Apartment rent,-1600,Housing,USD
2026-01-03,Netflix,-15.49,,USD
```

## Architecture and epistemic boundaries
- **TGA-Ω:** computes recorded inflows minus recorded outflows against a zero-net baseline; it does not infer a user's goals.
- **DTI-Ω:** reports observed transaction date span; true liquidity timing requires balances, due dates, and longer history.
- **HedgeOps-Ω:** risk scoring is withheld until verified balances, liabilities, and income continuity exist. The MVP must not fabricate a risk score.
- **TECT-Ω:** distinguishes arithmetic supported by supplied records from proposed scenario outputs.
- **Evidence:** summary includes calculation method/version, input count, and a generated identifier. Durable content-addressed evidence is future work.

## Security and privacy
No authentication, authorization, encryption-at-rest, durable database, tenant isolation, or bank integrations are implemented. Do not upload credentials or account/card identifiers. No scraping, credential collection, or undocumented Rocket Money APIs. CSV data is user-supplied and should be reconciled before use. Categorization is heuristic. Outputs are descriptive calculations, not financial, tax, credit, legal, or investment advice. No Rocket Money affiliation is claimed.

## Development
```bash
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```
CI runs formatting, tests, and Clippy.

## Roadmap
1. **MVP:** typed ledger, CSV import, deterministic analysis, scenario endpoint, dashboard and CI.
2. **Persistence and controls:** SQLite/PostgreSQL repository, migrations, authentication, authorization, audit trail, encryption and retention.
3. **Intelligence:** recurring payment detection, cash-flow timing, explainable anomalies, scenario comparison and human review.
4. **Assurance:** append-only evidence, content hashes, reproducible versions, red-team tests and formal TECT transitions.
5. **Integrations:** consent-based supported financial-data providers; no credential scraping.
6. **Commercial readiness:** security, privacy/legal, operational, accessibility and support reviews.

## License
MIT. See [LICENSE](LICENSE).
