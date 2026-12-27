import Lean

namespace ResearchOS.FinancialArithmetic

/-- Signed-ledger convention: net plus outflows reconstructs inflows. -/
theorem net_plus_outflows_recovers_inflows (income outflows : Int) :
    (income - outflows) + outflows = income := by
  omega

/-- A zero-net baseline is equivalent to equal inflows and outflows. -/
theorem zero_net_iff_balanced (income outflows : Int) :
    income - outflows = 0 ↔ income = outflows := by
  omega

end ResearchOS.FinancialArithmetic
