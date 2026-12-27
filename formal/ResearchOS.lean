import Std

namespace ResearchOS

def gap (income expenses : Nat) : Nat := expenses - income

theorem gap_nonnegative (income expenses : Nat) : 0 ≤ gap income expenses := by
  exact Nat.zero_le _

theorem no_gap_when_income_covers_expenses (income expenses : Nat)
    (h : expenses ≤ income) : gap income expenses = 0 := by
  exact Nat.sub_eq_zero_of_le h

theorem gap_equals_shortfall (income expenses : Nat)
    (h : income ≤ expenses) : gap income expenses + income = expenses := by
  exact Nat.sub_add_cancel h

end ResearchOS
