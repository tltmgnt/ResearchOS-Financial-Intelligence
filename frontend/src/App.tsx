import { FormEvent, useCallback, useEffect, useState } from "react";

type Analysis = {
  count: number;
  income_cents: number;
  expenses_cents: number;
  net_cents: number;
  gap_cents: number;
  lowest_balance_cents: number;
  lowest_balance_date: string | null;
  largest_category: string | null;
  largest_category_share: number;
  concentration_index: number;
  categories: Record<string, number>;
  recurring: { description: string; months: number; average_cents: number }[];
  governance_status: string;
  warnings: string[];
};
type Import = { id: number; sha256: string; imported_at: string; row_count: number };
type Transaction = { date: string; description: string; amount_cents: number; category: string; import_id: number };
type Scenario = { income_cents: number; expenses_cents: number; net_cents: number; gap_cents: number };

const money = (cents: number) => (cents / 100).toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
const percent = (value: number) => `${(value * 100).toFixed(1)}%`;

function parseCents(value: string): number | undefined {
  const match = /^(-?)(\d+)(?:\.(\d{1,2}))?$/.exec(value);
  if (!match) return undefined;
  const cents = Number(match[2]) * 100 + Number((match[3] ?? "").padEnd(2, "0"));
  if (!Number.isSafeInteger(cents) || cents > 10_000_000_000) return undefined;
  return match[1] ? -cents : cents;
}

async function api<T>(url: string, init?: RequestInit): Promise<T> {
  const response = await fetch(url, init);
  if (!response.ok) throw new Error(await response.text() || `HTTP ${response.status}`);
  return response.json() as Promise<T>;
}

export default function App() {
  const [analysis, setAnalysis] = useState<Analysis>();
  const [imports, setImports] = useState<Import[]>([]);
  const [transactions, setTransactions] = useState<Transaction[]>([]);
  const [opening, setOpening] = useState("0");
  const [openingCents, setOpeningCents] = useState(0);
  const [incomeChange, setIncomeChange] = useState("0");
  const [expenseChange, setExpenseChange] = useState("0");
  const [scenario, setScenario] = useState<Scenario>();
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(async (openingCents = 0) => {
    const [report, evidence, data] = await Promise.all([
      api<Analysis>(`/api/analysis?opening_cents=${openingCents}`),
      api<Import[]>("/api/imports"),
      api<Transaction[]>("/api/transactions"),
    ]);
    setAnalysis(report);
    setImports(evidence);
    setTransactions(data);
    setScenario(undefined);
  }, []);

  useEffect(() => { refresh().catch((e: Error) => setError(e.message)); }, [refresh]);

  async function upload(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const file = (form.elements.namedItem("file") as HTMLInputElement).files?.[0];
    if (!file) return;
    setBusy(true); setError(""); setMessage("");
    try {
      await api<Import>("/api/imports", { method: "POST", headers: { "Content-Type": "text/csv" }, body: file });
      form.reset();
      await refresh(openingCents);
      setMessage("Import saved with its evidence hash.");
    } catch (e) { setError((e as Error).message); }
    finally { setBusy(false); }
  }

  async function updateOpening(event: FormEvent) {
    event.preventDefault(); setError("");
    const cents = parseCents(opening);
    if (cents === undefined) {
      setError("Enter an opening balance with at most two decimal places."); return;
    }
    try { await refresh(cents); setOpeningCents(cents); } catch (e) { setError((e as Error).message); }
  }

  async function runScenario(event: FormEvent) {
    event.preventDefault(); setError("");
    try {
      setScenario(await api<Scenario>("/api/scenario", {
        method: "POST", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ income_change_percent: Number(incomeChange), expense_change_percent: Number(expenseChange) }),
      }));
    } catch (e) { setError((e as Error).message); }
  }

  return <main>
    <header><div><p className="eyebrow">Independent financial intelligence</p><h1>ResearchOS Ω</h1></div><p>Local, evidence-led analysis</p></header>
    <p className="notice">Exploratory analysis only. Not financial advice; results require human review.</p>
    {error && <p role="alert" className="error">{error}</p>}
    {message && <p role="status">{message}</p>}
    <section>
      <h2>Import transactions</h2>
      <p>CSV columns: date (YYYY-MM-DD), description, amount, and optional category. Income is positive; expenses are negative.</p>
      <form onSubmit={upload}><label>CSV file <input name="file" type="file" accept=".csv,text/csv" required /></label><button disabled={busy}>{busy ? "Importing…" : "Import CSV"}</button></form>
    </section>
    {analysis && <>
      <section><h2>TGA-Ω · Financial gap</h2>
        <div className="grid">
          <div className="metric"><span>Income</span><strong>{money(analysis.income_cents)}</strong></div>
          <div className="metric"><span>Expenses</span><strong>{money(analysis.expenses_cents)}</strong></div>
          <div className="metric"><span>Net</span><strong>{money(analysis.net_cents)}</strong></div>
          <div className="metric"><span>Gap</span><strong>{money(analysis.gap_cents)}</strong></div>
        </div><p>Totals across {analysis.count} imported transactions, not a monthly forecast.</p>
      </section>
      <section><h2>DTI-Ω · Cash-flow timing</h2>
        <form onSubmit={updateOpening}><label>Opening balance <input type="number" step="0.01" value={opening} onChange={e => setOpening(e.target.value)} required /></label><button>Update</button></form>
        <p>Lowest observed end-of-day balance: <strong>{money(analysis.lowest_balance_cents)}</strong>{analysis.lowest_balance_date ? ` on ${analysis.lowest_balance_date}` : " at opening"}.</p>
      </section>
      <section><h2>HedgeOps-Ω · Spending concentration</h2>
        <p>Largest category: <strong>{analysis.largest_category ?? "None"}</strong> ({percent(analysis.largest_category_share)}). Concentration index: {analysis.concentration_index.toFixed(3)} (0–1).</p>
        <ul>{Object.entries(analysis.categories).map(([name, value]) => <li key={name}>{name}: {money(value)}</li>)}</ul>
        <h3>Recurring expense candidates</h3>
        {analysis.recurring.length ? <ul>{analysis.recurring.map(item => <li key={item.description}>{item.description}: {money(item.average_cents)} average over {item.months} months</li>)}</ul> : <p>No candidates detected.</p>}
      </section>
      <section><h2>Scenario analysis</h2><p>Apply percentage changes to the observed totals; this does not change stored data.</p>
        <form onSubmit={runScenario}><label>Income change (%) <input type="number" min="-100" max="100" step="1" value={incomeChange} onChange={e => setIncomeChange(e.target.value)} required /></label>
          <label>Expense change (%) <input type="number" min="-100" max="100" step="1" value={expenseChange} onChange={e => setExpenseChange(e.target.value)} required /></label><button>Calculate</button></form>
        {scenario && <p>Scenario net: <strong>{money(scenario.net_cents)}</strong>; gap: <strong>{money(scenario.gap_cents)}</strong>.</p>}
      </section>
      <section><h2>TECT-Ω · Governance</h2><p>Status: <strong>{analysis.governance_status}</strong>. This is a rule-based review flag, not an approval.</p>
        {analysis.warnings.length ? <ul>{analysis.warnings.map(w => <li key={w}>{w}</li>)}</ul> : <p>No rule triggered; human review is still required.</p>}
      </section>
      <section><h2>Evidence provenance</h2>{imports.length ? <div className="scroll"><table><thead><tr><th>Import</th><th>UTC time</th><th>Rows</th><th>SHA-256 of original file</th></tr></thead><tbody>{imports.map(item => <tr key={item.id}><td>{item.id}</td><td>{item.imported_at}</td><td>{item.row_count}</td><td className="hash">{item.sha256}</td></tr>)}</tbody></table></div> : <p>No evidence imported.</p>}</section>
      <section><h2>Transactions</h2><div className="scroll"><table><thead><tr><th>Date</th><th>Description</th><th>Amount</th><th>Category</th><th>Import</th></tr></thead><tbody>{transactions.map((item, i) => <tr key={i}><td>{item.date}</td><td>{item.description}</td><td>{money(item.amount_cents)}</td><td>{item.category}</td><td>{item.import_id}</td></tr>)}</tbody></table></div></section>
    </>}
  </main>;
}
