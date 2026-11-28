//! A signed-in connection: the todob2 client plus the token broker that keeps it authorized.

use crate::store::Store;
use jiff::Timestamp;
use mstodo_api::{Broker, Client, Error, RealtimeEvent, Result};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

/// Renew this long before the token expires.
const RENEW_BEFORE_SECS: i64 = 5 * 60;

pub struct Session {
    client: Client,
    broker: Mutex<Broker>,
    exp: AtomicI64,
}

impl Session {
    /// Wait for the first token of the page (the user may have to sign in first). On failure the
    /// broker comes back, so a retry reuses the same page instead of opening another.
    pub fn connect(broker: Broker) -> std::result::Result<Session, (Error, Broker)> {
        let auth = match broker.next(Duration::from_secs(15 * 60)) {
            Ok(auth) => auth,
            Err(e) => return Err((e, broker)),
        };
        let exp = AtomicI64::new(auth.exp);
        Ok(Session {
            client: Client::new(auth),
            broker: Mutex::new(broker),
            exp,
        })
    }

    fn renew(&self, wait: bool) -> Result<()> {
        let mut broker = self.broker.lock().unwrap_or_else(|e| e.into_inner());
        if wait {
            broker.refresh()?;
            let auth = broker.next(Duration::from_secs(120))?;
            self.exp.store(auth.exp, Ordering::Relaxed);
            self.client.set_auth(auth);
        } else if let Some(auth) = broker.latest() {
            self.exp.store(auth.exp, Ordering::Relaxed);
            self.client.set_auth(auth);
        }
        Ok(())
    }

    /// Run one API call: picks up newer tokens, renews one about to expire, retries once on 401.
    pub fn call<T>(&self, f: impl Fn(&Client) -> Result<T>) -> Result<T> {
        self.renew(false)?;
        let exp = self.exp.load(Ordering::Relaxed);
        if exp > 0 && exp - Timestamp::now().as_second() < RENEW_BEFORE_SECS {
            self.renew(true)?;
        }
        match f(&self.client) {
            Err(e) if e.is_unauthorized() => {
                log::info!("todob2 said 401, renewing the token");
                self.renew(true)?;
                f(&self.client)
            }
            other => other,
        }
    }

    /// Every list and its tasks. A list that fails to load keeps the tasks it had in `previous`
    /// (an empty list would be a lie, and would overwrite the offline copy); its name is returned.
    pub fn load_all(&self, previous: &Store) -> Result<(Store, Vec<String>)> {
        let mut store = Store {
            folders: self.call(|c| c.folders())?,
            ..Store::default()
        };
        let mut failed = Vec::new();
        for folder in store.folders.clone() {
            match self.call(|c| c.tasks(&folder.id)) {
                Ok(tasks) => store.set_folder_tasks(&folder.id, tasks),
                Err(e) => {
                    log::warn!("loading tasks of a list ({:?}): {e}", folder.folder_type);
                    store.keep_tasks_from(previous, &folder.id);
                    failed.push(folder.name.clone());
                }
            }
        }
        Ok((store, failed))
    }

    /// Follow `/realtime` forever, reconnecting with backoff; calls `on_event` for every event but
    /// keep-alives. Blocks: run it on its own thread.
    pub fn realtime(&self, mut on_event: impl FnMut(RealtimeEvent)) -> ! {
        let mut backoff = 1;
        loop {
            match self.call(|c| c.realtime()) {
                Ok(stream) => {
                    backoff = 1;
                    for event in stream {
                        match event {
                            Ok(e) if e.kind == "KeepAlive" => {}
                            Ok(e) => on_event(e),
                            Err(Error::Json(e)) => log::debug!("realtime: odd event: {e}"),
                            Err(e) => {
                                log::info!("realtime dropped: {e}");
                                break;
                            }
                        }
                    }
                }
                Err(e) => log::info!("realtime: {e}"),
            }
            std::thread::sleep(Duration::from_secs(backoff));
            backoff = (backoff * 2).min(300);
        }
    }
}
