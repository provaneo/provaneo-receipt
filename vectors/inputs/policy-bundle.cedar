// policy bundle pb_2026_12_18_a
forbid (
  principal,
  action == Action::"payments.refunds.create",
  resource in Estate::"payments"
) when {
  context.amount_bucket == "100-500" &&
  context.refunds_today_per_principal >= 3
};
