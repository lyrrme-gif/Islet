// One browser job at a time, with a time limit and a way to stop it.
// Ported from app/browser/index.js (MIT). Not used yet.
#![allow(dead_code)] // nothing calls it yet

use std::sync::atomic::{AtomicBool, Ordering}; // flags shared between threads
use std::time::{Duration, Instant}; // the time limit

const LIMIT: Duration = Duration::from_secs(30); // a job may take this long

#[derive(Default)] // free and not cancelled
pub struct Gate {
    busy: AtomicBool,      // a job is running
    cancelled: AtomicBool, // it was asked to stop
}

pub struct Job<'a> {
    gate: &'a Gate, // where it runs
    until: Instant, // its deadline
}

impl Gate {
    /// Start a job. Refused while another one runs.
    pub fn begin(&self) -> Result<Job<'_>, &'static str> {
        if self.busy.swap(true, Ordering::SeqCst) { return Err("refused") } // one at a time
        self.cancelled.store(false, Ordering::SeqCst); // an old stop does not count
        Ok(Job { gate: self, until: Instant::now() + LIMIT })
    }

    /// Stop the job that is running, if any.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
}

impl Job<'_> {
    /// Call between steps. `code` is the reason to give when time is up.
    pub fn check(&self, code: &'static str) -> Result<(), &'static str> {
        if self.gate.cancelled.load(Ordering::SeqCst) { return Err("cancelled") }
        if Instant::now() >= self.until { return Err(code) }
        Ok(())
    }
}

// The gate opens again however the job ends.
impl Drop for Job<'_> {
    fn drop(&mut self) {
        self.gate.busy.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn one_job_at_a_time_and_it_can_be_stopped() {
        let gate = Gate::default();
        let job = gate.begin().unwrap();
        assert_eq!(gate.begin().err(), Some("refused"));
        assert_eq!(job.check("load"), Ok(()));
        gate.cancel();
        assert_eq!(job.check("load"), Err("cancelled"));
        drop(job);
        assert!(gate.begin().unwrap().check("load").is_ok());
    }
}