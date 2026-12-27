# Validation and evidence status

## Implemented checks
- Rust unit tests cover merchant categorization, signed arithmetic, cross-currency separation, and scenario input bounds.
- GitHub Actions runs Rust formatting, tests, Clippy, and a frontend production build.
- Lean 4 contains small arithmetic lemmas for the signed-ledger convention. These are not a proof of the overall application or financial recommendations.

## Claims boundary
- Transaction summaries are deterministic arithmetic over user-supplied records.
- CSV categories and recurring-payment candidates are heuristics, not verified facts.
- Recurring candidates require repeated negative transactions in at least two distinct calendar months; the classifier does not infer contract terms or guarantee future charges.
- The scenario engine is a constant-input arithmetic projection, not a probabilistic forecast.
- No risk score is emitted without verified balance, liability, and income-continuity inputs.
- Evidence identifiers are run identifiers in this MVP, not cryptographic content hashes or tamper-evident attestations.

## Required before real financial-data use
1. Durable encrypted storage, key management, tenant isolation, authentication and authorization.
2. Threat model, security review, privacy and data-retention policy.
3. Import reconciliation, duplicate detection, correction/undo workflow, and multi-currency exchange-rate policy.
4. Integration consent and provider security review.
5. Reproducible, content-addressed evidence records and audit export.
6. External testing, accessibility review, backup/restore tests and incident response.

Do not represent the prototype as production-ready or as a substitute for a qualified financial professional.
