//! Credits, rate limiting and generation history.

use serde::{Deserialize, Serialize};

pub const FREE_START_CREDITS: u32 = 3;
pub const PRO_MONTHLY_CREDITS: u32 = 10;
pub const PRO_QUARTERLY_CREDITS: u32 = 30;
pub const PRO_YEARLY_CREDITS: u32 = 120;
pub const RATE_LIMIT_COUNT: usize = 10;
pub const RATE_LIMIT_WINDOW_MS: u64 = 60_000;
pub const MAX_SOURCE_BYTES: usize = 12 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Plan {
    Free,
    ProMonthly,
    ProQuarterly,
    ProYearly,
}

impl Plan {
    pub fn period_credits(self) -> u32 {
        match self {
            Plan::Free => FREE_START_CREDITS,
            Plan::ProMonthly => PRO_MONTHLY_CREDITS,
            Plan::ProQuarterly => PRO_QUARTERLY_CREDITS,
            Plan::ProYearly => PRO_YEARLY_CREDITS,
        }
    }
    pub fn period_ms(self) -> u64 {
        match self {
            Plan::Free => u64::MAX,
            Plan::ProMonthly => 30 * 86_400_000,
            Plan::ProQuarterly => 90 * 86_400_000,
            Plan::ProYearly => 365 * 86_400_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ledger {
    pub plan: Plan,
    /// Credits bought separately: never expire and are spent after plan credits.
    pub bought: u32,
    /// Remaining plan credits for the current period.
    pub plan_credits: u32,
    pub period_started_ms: u64,
    /// Recent generation timestamps in ms (for the rate limit).
    #[serde(default)]
    pub attempts_ms: Vec<u64>,
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub at_ms: u64,
    pub preset_id: String,
    pub prompt: String,
    pub strength: f32,
    pub aspect: String,
    pub resolution: String,
    pub credits: u32,
    pub provider: String,
    pub failed: bool,
    #[serde(default)]
    pub refunded: bool,
}

impl Ledger {
    pub fn new(plan: Plan, now_ms: u64) -> Self {
        Self {
            plan,
            bought: 0,
            plan_credits: plan.period_credits(),
            period_started_ms: now_ms,
            attempts_ms: Vec::new(),
            history: Vec::new(),
        }
    }

    /// Roll over plan credits when the billing period has elapsed.
    pub fn refresh(&mut self, now_ms: u64) {
        let period = self.plan.period_ms();
        if period != u64::MAX && now_ms.saturating_sub(self.period_started_ms) >= period {
            self.plan_credits = self.plan.period_credits();
            self.period_started_ms = now_ms;
        }
    }

    pub fn available(&self) -> u32 {
        self.plan_credits + self.bought
    }

    /// Seconds until the rate limit allows the next attempt, 0 if allowed.
    pub fn rate_limited_for_ms(&mut self, now_ms: u64) -> u64 {
        self.attempts_ms
            .retain(|t| now_ms.saturating_sub(*t) < RATE_LIMIT_WINDOW_MS);
        if self.attempts_ms.len() < RATE_LIMIT_COUNT {
            return 0;
        }
        let oldest = self.attempts_ms[0];
        RATE_LIMIT_WINDOW_MS.saturating_sub(now_ms.saturating_sub(oldest))
    }

    pub fn record_attempt(&mut self, now_ms: u64) {
        self.attempts_ms.push(now_ms);
    }

    /// Debit credits: plan credits first, then bought credits.
    pub fn debit(&mut self, credits: u32) {
        let from_plan = self.plan_credits.min(credits);
        self.plan_credits -= from_plan;
        self.bought -= credits - from_plan;
    }

    pub fn refund(&mut self, credits: u32) {
        self.bought = self.bought.saturating_add(credits);
    }

    pub fn add_bought(&mut self, credits: u32) {
        self.bought = self.bought.saturating_add(credits);
    }
}
