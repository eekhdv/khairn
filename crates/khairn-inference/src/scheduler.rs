use std::sync::{Arc, Mutex};

use khairn_domain::InferencePriority;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone)]
struct ActiveJob {
    id: u64,
    priority: InferencePriority,
    token: CancellationToken,
}

/// Handle returned to callers running an inference job under the 4-tier priority scheduler.
#[derive(Debug)]
pub struct ScheduledJob {
    id: u64,
    priority: InferencePriority,
    token: CancellationToken,
    inner: Arc<Mutex<SchedulerState>>,
}

impl ScheduledJob {
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn priority(&self) -> InferencePriority {
        self.priority
    }

    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    pub fn cancellation_token(&self) -> CancellationToken {
        self.token.clone()
    }
}

impl Drop for ScheduledJob {
    fn drop(&mut self) {
        if let Ok(mut state) = self.inner.lock() {
            state.active.retain(|job| job.id != self.id);
        }
    }
}

#[derive(Debug, Default)]
struct SchedulerState {
    next_id: u64,
    active: Vec<ActiveJob>,
}

/// 4-tier pre-emptive scheduler (`P0` > `P1` > `P2` > `P3`) enforcing ADR-0005.
///
/// - `P0Realtime` jobs are never cancelled.
/// - `P1Interactive` pre-empts active `P2Notes` and `P3Ambient` jobs.
/// - `P2Notes` pre-empts active `P3Ambient` jobs.
#[derive(Debug, Clone, Default)]
pub struct InferenceScheduler {
    inner: Arc<Mutex<SchedulerState>>,
}

impl InferenceScheduler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&self, priority: InferencePriority) -> ScheduledJob {
        let token = CancellationToken::new();
        let mut id = 0;

        if let Ok(mut state) = self.inner.lock() {
            if priority == InferencePriority::P1Interactive {
                for job in &state.active {
                    if matches!(
                        job.priority,
                        InferencePriority::P2Notes | InferencePriority::P3Ambient
                    ) {
                        job.token.cancel();
                    }
                }
            } else if priority == InferencePriority::P2Notes {
                for job in &state.active {
                    if job.priority == InferencePriority::P3Ambient {
                        job.token.cancel();
                    }
                }
            }

            state.next_id = state.next_id.saturating_add(1);
            id = state.next_id;
            state.active.push(ActiveJob {
                id,
                priority,
                token: token.clone(),
            });
        }

        ScheduledJob {
            id,
            priority,
            token,
            inner: Arc::clone(&self.inner),
        }
    }

    pub fn active_count(&self) -> usize {
        self.inner
            .lock()
            .map(|state| state.active.len())
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_p2_and_p3_running_when_p1_arrives_then_cancels_lower_tiers_but_keeps_p0() {
        let scheduler = InferenceScheduler::new();
        let p0 = scheduler.enqueue(InferencePriority::P0Realtime);
        let p2 = scheduler.enqueue(InferencePriority::P2Notes);
        let p3 = scheduler.enqueue(InferencePriority::P3Ambient);

        let p1 = scheduler.enqueue(InferencePriority::P1Interactive);

        assert!(!p0.is_cancelled());
        assert!(!p1.is_cancelled());
        assert!(p2.is_cancelled());
        assert!(p3.is_cancelled());
        assert_eq!(scheduler.active_count(), 4);

        drop(p2);
        drop(p3);
        assert_eq!(scheduler.active_count(), 2);
    }

    #[test]
    fn given_p1_running_when_p2_arrives_then_p1_is_never_cancelled() {
        let scheduler = InferenceScheduler::new();
        let p1 = scheduler.enqueue(InferencePriority::P1Interactive);
        let p3 = scheduler.enqueue(InferencePriority::P3Ambient);
        let p2 = scheduler.enqueue(InferencePriority::P2Notes);

        assert!(!p1.is_cancelled());
        assert!(!p2.is_cancelled());
        assert!(p3.is_cancelled());
    }
}
