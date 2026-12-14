use std::collections::VecDeque;
use std::time::{Duration, Instant};

use rc_link::{LinkError, PairingCode};

// Wrong codes allowed within `FAILURE_WINDOW` before pairing locks until the user asks for a new code.
pub const MAX_FAILURES: usize = 5;
pub const FAILURE_WINDOW: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptOutcome {
    Paired,
    WrongCode,
    // The connection failed for another reason, such as the phone going away mid-handshake.
    Abandoned,
}

/*
    The pairing code and its guard against guessing. Every attempt that reaches the code
    uses it up, so each guess is against a fresh code, and too many wrong codes in a short
    time lock pairing until the user makes a new code on the PC.
*/
pub struct PairingGate {
    code: PairingCode,
    failures: VecDeque<Instant>,
    locked: bool,
}

impl PairingGate {
    pub fn new() -> Result<PairingGate, LinkError> {
        Ok(PairingGate {
            code: PairingCode::generate()?,
            failures: VecDeque::new(),
            locked: false,
        })
    }

    // The code to show, or `None` while pairing is locked.
    pub fn visible_code(&self) -> Option<&PairingCode> {
        if self.locked {
            None
        } else {
            Some(&self.code)
        }
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    // The code an incoming pairing attempt must match, or `None` while locked.
    pub fn begin_attempt(&self) -> Option<PairingCode> {
        self.visible_code().cloned()
    }

    pub fn finish_attempt(
        &mut self,
        outcome: AttemptOutcome,
        now: Instant,
    ) -> Result<(), LinkError> {
        if outcome == AttemptOutcome::WrongCode {
            self.failures.push_back(now);
            while self
                .failures
                .front()
                .is_some_and(|failed_at| now.duration_since(*failed_at) > FAILURE_WINDOW)
            {
                self.failures.pop_front();
            }
            if self.failures.len() >= MAX_FAILURES {
                self.locked = true;
            }
        }
        self.code = PairingCode::generate()?;
        Ok(())
    }

    // A fresh code chosen by the user; also lifts a lock.
    pub fn renew(&mut self) -> Result<(), LinkError> {
        self.code = PairingCode::generate()?;
        self.failures.clear();
        self.locked = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_attempt_uses_up_the_code() {
        let mut gate = PairingGate::new().expect("gate");
        let now = Instant::now();
        for outcome in [
            AttemptOutcome::Paired,
            AttemptOutcome::Abandoned,
            AttemptOutcome::WrongCode,
        ] {
            let before = gate.begin_attempt().expect("open");
            // Codes are random, so retry the rare case where the new code repeats the old one.
            let mut changed = false;
            for _ in 0..5 {
                gate.finish_attempt(outcome, now).expect("finish");
                if gate.visible_code() != Some(&before) {
                    changed = true;
                    break;
                }
            }
            assert!(changed);
        }
    }

    #[test]
    fn locks_after_too_many_wrong_codes_and_renew_unlocks() {
        let mut gate = PairingGate::new().expect("gate");
        let now = Instant::now();
        for _ in 0..MAX_FAILURES - 1 {
            gate.finish_attempt(AttemptOutcome::WrongCode, now)
                .expect("finish");
        }
        assert!(!gate.is_locked());
        gate.finish_attempt(AttemptOutcome::WrongCode, now)
            .expect("finish");
        assert!(gate.is_locked());
        assert!(gate.begin_attempt().is_none());
        assert!(gate.visible_code().is_none());

        gate.renew().expect("renew");
        assert!(!gate.is_locked());
        assert!(gate.begin_attempt().is_some());
    }

    #[test]
    fn old_failures_expire() {
        let mut gate = PairingGate::new().expect("gate");
        let start = Instant::now();
        for _ in 0..MAX_FAILURES - 1 {
            gate.finish_attempt(AttemptOutcome::WrongCode, start)
                .expect("finish");
        }
        let later = start + FAILURE_WINDOW + Duration::from_secs(1);
        gate.finish_attempt(AttemptOutcome::WrongCode, later)
            .expect("finish");
        assert!(!gate.is_locked());
    }

    #[test]
    fn successful_pairing_does_not_count_as_failure() {
        let mut gate = PairingGate::new().expect("gate");
        let now = Instant::now();
        for _ in 0..MAX_FAILURES * 2 {
            gate.finish_attempt(AttemptOutcome::Paired, now)
                .expect("finish");
        }
        assert!(!gate.is_locked());
    }
}
