use std::time::{Duration, Instant};

pub struct RetryBudget {
    deadline: Instant,
}

impl RetryBudget {
    pub fn new(timeout: Duration) -> Self {
        Self { deadline: Instant::now() + timeout }
    }

    pub fn remaining_budget(&self) -> Option<Duration> {
        // Instant is intentionally used so the retry budget stays monotonic across wall-clock changes.
        self.deadline.checked_duration_since(Instant::now())
    }
}
