//! Blocking work off the UI thread. `Live` runs it on a thread and hands the result back through
//! the app handle; `Manual` (tests) keeps the results until `drain`.

use super::State;
use rune::AppHandle;
use std::sync::{Arc, Mutex};

type Done = Box<dyn FnOnce(&mut State) + Send>;

#[derive(Clone)]
pub enum Jobs {
    Live(AppHandle<State>),
    Manual(Arc<Mutex<Vec<Done>>>),
}

impl Jobs {
    pub fn manual() -> Jobs {
        Jobs::Manual(Arc::default())
    }

    /// Run `work` off the UI thread, then `done` on it.
    pub fn spawn<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut State, T) + Send + 'static,
    ) {
        match self {
            Jobs::Live(handle) => {
                let handle = handle.clone();
                std::thread::spawn(move || {
                    let result = work();
                    handle.update(move |state: &mut State, tx: &mut rune::Tx| {
                        done(state, result);
                        crate::ui::fx::drain(state, tx);
                    });
                });
            }
            Jobs::Manual(queue) => {
                let result = work();
                queue
                    .lock()
                    .expect("jobs queue")
                    .push(Box::new(move |state| done(state, result)));
            }
        }
    }
}
