//! The periodic tick: realtime events, retries, reminders, deferred saves.

use super::State;
use jiff::Timestamp;
use mstodo_api::RealtimeEvent;
use std::time::{Duration, Instant};

/// How often the window calls `State::tick`.
pub const TICK: Duration = Duration::from_millis(500);

impl State {
    pub fn tick(&mut self) {
        if let Some(signin) = &mut self.signin {
            signin.poll();
        }
        if self
            .window_dirty
            .is_some_and(|at| at.elapsed() >= Duration::from_millis(600))
        {
            self.save_window_state();
        }
        let now = Timestamp::now();
        let events: Vec<RealtimeEvent> = self
            .realtime
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            self.on_realtime(event);
        }
        let age = self
            .last_sync
            .map_or(i64::MAX, |t| now.as_second() - t.as_second());
        if self.session.is_some() && age > 5 * 60 && self.sync_due.is_none() {
            self.sync_due = Some(Instant::now());
        }
        if !self.outbox.is_empty()
            && !self.waiting_for_service()
            && self
                .last_drain
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(15))
        {
            self.drain();
        }
        if self.sync_due.is_some_and(|due| Instant::now() >= due)
            && self.pending.is_empty()
            && self.outbox.is_empty()
        {
            self.sync();
        }
        if self
            .frozen
            .as_ref()
            .is_some_and(|(_, _, until)| Instant::now() >= *until)
        {
            self.frozen = None;
        }
        if self
            .notice
            .as_ref()
            .is_some_and(|n| n.at.elapsed() >= super::model::NOTICE_FOR)
        {
            self.notice = None;
        }
        self.notify_reminders(now);
    }

    fn notify_reminders(&mut self, now: Timestamp) {
        let due: Vec<String> = self
            .store
            .reminders_between(self.reminders_checked, now)
            .iter()
            .map(|t| t.subject.clone())
            .collect();
        self.reminders_checked = now;
        if due.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            for subject in due {
                let shown = notify_rust::Notification::new()
                    .appname("mstodo")
                    .summary("Reminder")
                    .body(&subject)
                    .icon("mstodo-rs")
                    .show();
                if let Err(e) = shown {
                    log::warn!("reminder notification: {e}");
                }
            }
        });
    }
}
