import { useEffect, useState } from "react";

type Summary = {
  transaction_count: number; income: string; expenses: string; net: string;
  savings_rate: string | null; category_spend: { category: string; spend: string }[];
  analysis: { tga_omega: { status: string; interpretation: string }; dti_omega: { temporal_coverage_days: number }; tect_omega: { state: string; scope: string } };
  recurring_candidates: { merchant: string; currency: string; occurrences: number; distinct_months: number; average_amount: string; classification: string; confidence: string }[];\n  evidence: { id: string; method: string; input_records: number; reproducible: boolean };
};
const API = import.meta.env.VITE_API_URL ?? "http://127.0.0.1:8080";
const money = (value?: string | null) => value == null ? "—" : new Intl.NumberFormat("en-US", { style: "currency", currency: "USD" }).format(Number(value));

export default function App() {
  const [summary, setSummary] = useState<Summary | null>(null);
  const [csv, setCsv] = useState("");
  const [message, setMessage] = useState("Connecting to local API…");
  const [busy, setBusy] = useState(false);
  async function refresh() {
    try { const r = await fetch(`${API}/api/v1/analysis/summary`); if (!r.ok) throw new Error(await r.text()); setSummary(await r.json()); setMessage("Connected · local in-memory ledger"); }
    catch (e) { setMessage(e instanceof Error ? e.message : "API unavailable"); }
  }
  useEffect(() => { void refresh(); }, []);
  async function importCsv() {
    setBusy(true);
    try {
      const r = await fetch(`${API}/api/v1/import/csv`, { method: "POST", headers: { "Content-Type": "text/csv" }, body: csv });
      const data = await r.json(); if (!r.ok) throw new Error(data.error ?? JSON.stringify(data));
      setMessage(`Imported ${data.imported} transactions`); await refresh();
    } catch (e) { setMessage(e instanceof Error ? e.message : "Import failed"); }
    finally { setBusy(false); }
  }
  return <main className="shell">
    <header><div className="mark">Ω</div><div><p className="eyebrow">RESEARCHOS Ω</p><h1>Financial Intelligence</h1><p className="muted">A transparent view of the financial records you choose to import.</p></div></header>
    <div className="status"><span className="dot" />{message}</div>
    <section className="grid">
      <article className="metric"><span>Recorded inflows</span><strong>{money(summary?.income)}</strong></article>
      <article className="metric"><span>Recorded outflows</span><strong>{money(summary?.expenses)}</strong></article>
      <article className="metric"><span>Net recorded</span><strong>{money(summary?.net)}</strong></article>
      <article className="metric"><span>Savings rate</span><strong>{summary?.savings_rate == null ? "—" : `${Number(summary.savings_rate).toFixed(1)}%`}</strong></article>
    </section>
    <section className="panel">
      <div className="panel-head"><div><p className="eyebrow">DATA INGESTION</p><h2>Import transactions</h2></div><span className="tag">CSV · local</span></div>
      <p className="muted">Required columns: date, description, amount. Use positive values for inflows and negative values for outflows.</p>
      <textarea value={csv} onChange={e => setCsv(e.target.value)} placeholder={"date,description,amount,category,currency\n2026-01-01,Salary,4200,Income,USD\n2026-01-02,Rent,-1600,Housing,USD"} />
      <button disabled={busy || !csv.trim()} onClick={() => void importCsv()}>{busy ? "Importing…" : "Import CSV"}</button>
    </section>
    <section className="panel">
      <div className="panel-head"><div><p className="eyebrow">ANALYTICAL ENGINES</p><h2>Evidence-aware analysis</h2></div></div>
      <div className="engine-list">
        <div><b>TGA-Ω</b><span>{summary?.analysis.tga_omega.interpretation ?? "Awaiting ledger data."}</span></div>
        <div><b>DTI-Ω</b><span>{summary?.analysis.dti_omega.temporal_coverage_days ?? 0} days of observed transaction coverage.</span></div>
        <div><b>HedgeOps-Ω</b><span>Risk scoring withheld until verified balances, liabilities and income continuity are available.</span></div>
        <div><b>TECT-Ω</b><span>{summary?.analysis.tect_omega.scope ?? "Evidence scope will appear after analysis."}</span></div>
      </div>
      {summary && summary.recurring_candidates.length > 0 && <div className="recurring"><h3>Possible recurring expenses</h3>{summary.recurring_candidates.map(item => <p key={item.currency + item.merchant}><b>{item.merchant}</b> · {item.currency} {money(item.average_amount)} average · seen in {item.distinct_months} months <small>Candidate only</small></p>)}</div>}
      {summary && <p className="evidence">Evidence: {summary.evidence.method} · {summary.evidence.input_records} records · {summary.evidence.id}</p>}
    </section>
    <footer>Prototype only · No bank connection · No individualized financial advice · Data clears when the API restarts.</footer>
  </main>;
}
