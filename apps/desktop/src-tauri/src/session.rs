//! A process owns at most one unlocked vault. Generation checks prevent a stale
//! result or a late file dialog from operating on a different account.
use mnemos_core::{Vault, default_path};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::{Duration, Instant},
};

pub type Reply<T> = Result<T, &'static str>;

pub enum Choice {
    Default { create: bool },
    Open(PathBuf),
    New(PathBuf),
    Restore { from: PathBuf, to: PathBuf },
    Incognito,
}

#[derive(Clone, Serialize)]
pub struct SessionInfo {
    pub id: u64,
    pub name: String,
    pub incognito: bool,
    pub local_ai: bool,
}

#[derive(Serialize)]
pub struct PendingInfo {
    pub id: u64,
    pub name: String,
}

struct Session {
    info: SessionInfo,
    #[cfg(feature = "local-ai")]
    mode: crate::local_ai::Mode,
    // Only the operation worker locks this handle. The idle timer must never
    // wait for a SQL transaction, an import or a disk write to finish.
    vault: Arc<Mutex<Vault>>,
    deadline: Instant,
    timeout: Duration,
}

#[derive(Default)]
struct Workspace {
    generation: u64,
    active: Option<Session>,
    pending: Option<Choice>,
}

#[derive(Default)]
pub struct Hub {
    inner: Mutex<Workspace>,
    changed: Condvar,
}

impl Choice {
    fn display_name(&self) -> String {
        let path = match self {
            Self::Default { .. } | Self::Incognito => return String::new(),
            Self::Open(path) | Self::New(path) | Self::Restore { to: path, .. } => path,
        };
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string()
    }

    fn unlock(&self, phrase: &str) -> Reply<Vault> {
        match self {
            Self::Default { create } => {
                let path = default_path().map_err(|_| "location")?;
                if *create {
                    Vault::create(&path, phrase).map_err(|_| "create")
                } else {
                    Vault::open(&path, phrase).map_err(|_| "unlock")
                }
            }
            Self::Open(path) => Vault::open(path, phrase).map_err(|_| "unlock"),
            Self::New(path) => Vault::create(path, phrase).map_err(|_| "create"),
            Self::Restore { from, to } => Vault::restore(from, to, phrase).map_err(|_| "restore"),
            Self::Incognito => Vault::incognito().map_err(|_| "temporary"),
        }
    }
}

impl Hub {
    fn state(&self) -> Reply<MutexGuard<'_, Workspace>> {
        self.inner.lock().map_err(|_| "unavailable")
    }

    /// A reloaded webview must never inherit an authenticated session.
    pub fn reset(&self) -> Reply<()> {
        let mut state = self.state()?;
        state.generation += 1;
        state.active = None;
        state.pending = None;
        self.changed.notify_one();
        Ok(())
    }

    pub fn choose(&self, choice: Choice) -> Reply<PendingInfo> {
        let mut state = self.state()?;
        if state.active.is_some() {
            return Err("active");
        }
        state.generation += 1;
        let info = PendingInfo {
            id: state.generation,
            name: choice.display_name(),
        };
        state.pending = Some(choice);
        Ok(info)
    }

    pub fn unlock(&self, selection: u64, phrase: &str, minutes: u8) -> Reply<SessionInfo> {
        let mut state = self.state()?;
        if state.generation != selection || state.active.is_some() {
            return Err("selection");
        }
        let choice = state.pending.as_ref().ok_or("selection")?;
        let incognito = matches!(choice, Choice::Incognito);
        if !incognito && !(12..=1024).contains(&phrase.len()) {
            return Err("length");
        }
        let timeout = idle_duration(minutes)?;
        let vault = choice.unlock(phrase)?;
        let info = SessionInfo {
            id: selection,
            name: choice.display_name(),
            incognito,
            local_ai: !incognito && cfg!(feature = "local-ai"),
        };
        state.active = Some(Session {
            info: info.clone(),
            #[cfg(feature = "local-ai")]
            mode: crate::local_ai::Mode::Lightweight,
            vault: Arc::new(Mutex::new(vault)),
            deadline: Instant::now() + timeout,
            timeout,
        });
        state.pending = None;
        self.changed.notify_one();
        Ok(info)
    }

    fn current(state: &Workspace, id: u64) -> Reply<&Session> {
        let session = state.active.as_ref().ok_or("locked")?;
        if session.info.id != id || session.deadline <= Instant::now() {
            return Err("locked");
        }
        Ok(session)
    }

    #[cfg(feature = "local-ai")]
    pub fn computing(
        &self,
        id: u64,
        new_mode: Option<crate::local_ai::Mode>,
    ) -> Reply<crate::local_ai::Mode> {
        let mut state = self.state()?;
        if !Self::current(&state, id)?.info.local_ai {
            return Err("disabled");
        }
        let session = state.active.as_mut().ok_or("locked")?;
        if let Some(mode) = new_mode {
            session.mode = mode;
        }
        Ok(session.mode)
    }

    pub fn with_session<T>(
        &self,
        id: u64,
        operation: impl FnOnce(&mut Vault, bool) -> Reply<T>,
    ) -> Reply<T> {
        let handle = {
            let state = self.state()?;
            Self::current(&state, id)?.vault.clone()
        };
        let mut vault = handle.lock().map_err(|_| "unavailable")?;
        // A queued operation may have waited behind a long import. Reauthorize
        // after acquiring the vault, then release the deadline mutex immediately.
        let incognito = {
            let state = self.state()?;
            Self::current(&state, id)?.info.incognito
        };
        let result = operation(&mut vault, incognito);
        // An already authorized write can complete after lock. Do not return
        // any result or error from a closed or superseded session.
        let state = self.state()?;
        Self::current(&state, id)?;
        result
    }

    pub fn activity(&self, id: u64, minutes: u8) -> Reply<()> {
        let mut state = self.state()?;
        let active = state.active.as_mut().ok_or("locked")?;
        if active.info.id != id || active.deadline <= Instant::now() {
            return Err("locked");
        }
        active.timeout = idle_duration(minutes)?;
        active.deadline = Instant::now() + active.timeout;
        self.changed.notify_one();
        Ok(())
    }

    pub fn lock(&self, id: u64) -> Reply<()> {
        let mut state = self.state()?;
        if state.generation == id {
            state.active = None;
            state.pending = None;
            self.changed.notify_one();
        }
        Ok(())
    }

    /// Sleep until the actual deadline or a change. The webview is not trusted
    /// to schedule the lock because background windows may suspend JavaScript.
    pub fn wait_for_lock(&self) -> Reply<u64> {
        let mut state = self.state()?;
        loop {
            match state.active.as_ref() {
                None => {
                    state = self.changed.wait(state).map_err(|_| "unavailable")?;
                }
                Some(active) => {
                    let now = Instant::now();
                    if now >= active.deadline {
                        let id = active.info.id;
                        state.active = None;
                        return Ok(id);
                    }
                    let remaining = active.deadline - now;
                    state = self
                        .changed
                        .wait_timeout(state, remaining)
                        .map_err(|_| "unavailable")?
                        .0;
                }
            }
        }
    }
}

pub fn idle_duration(minutes: u8) -> Reply<Duration> {
    match minutes {
        1 | 5 | 10 | 15 | 30 | 60 => Ok(Duration::from_secs(u64::from(minutes) * 60)),
        _ => Err("settings"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wrong_phrase_does_not_create_a_vault_or_disclose_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("private.vault");
        let hub = Hub::default();
        let chosen = hub.choose(Choice::Open(path.clone())).unwrap();
        assert_eq!(
            hub.unlock(chosen.id, "example-only-secret", 5).err(),
            Some("unlock")
        );
        assert!(!path.exists());
    }

    #[test]
    fn switching_sessions_invalidates_requests_and_dialog_tickets() {
        let hub = Hub::default();
        let obsolete = hub.choose(Choice::Incognito).unwrap();
        let first = hub.choose(Choice::Incognito).unwrap();
        assert!(hub.unlock(obsolete.id, "", 5).is_err());
        assert!(hub.unlock(first.id, "", 0).is_err());
        let first = hub.unlock(first.id, "", 5).unwrap();
        hub.with_session(first.id, |vault, temporary| {
            assert!(temporary);
            vault
                .execute(json!({"op":"project","name":"First vault"}))
                .unwrap();
            Ok(())
        })
        .unwrap();
        assert!(hub.choose(Choice::Incognito).is_err());
        hub.lock(first.id).unwrap();
        let second = hub.choose(Choice::Incognito).unwrap();
        hub.unlock(second.id, "", 5).unwrap();
        assert_eq!(hub.with_session(first.id, |_, _| Ok(())), Err("locked"));
        hub.lock(first.id).unwrap();
        hub.with_session(second.id, |vault, _| {
            let projects = vault.execute(json!({"op":"projects"})).unwrap();
            assert!(!projects.to_string().contains("First vault"));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn expiry_notifies_while_busy_and_suppresses_results_after_unlock() {
        use std::sync::mpsc::channel;
        let hub = Hub::default();
        let id = hub.choose(Choice::Incognito).unwrap().id;
        hub.unlock(id, "", 1).unwrap();
        let (running, started) = channel();
        let (finish, resume) = channel();
        let (notify, locked) = channel();
        let bound = Duration::from_secs(3);
        std::thread::scope(|scope| {
            let hub = &hub;
            let worker = scope.spawn(move || {
                hub.with_session(id, |_, _| {
                    running.send(()).unwrap();
                    resume.recv_timeout(bound).unwrap();
                    Ok("private result")
                })
            });
            started.recv_timeout(bound).unwrap();
            let timer = scope.spawn(|| notify.send(hub.wait_for_lock()).unwrap());
            {
                let mut state = hub.state().unwrap();
                state.active.as_mut().unwrap().deadline = Instant::now();
                hub.changed.notify_one();
            }
            assert_eq!(locked.recv_timeout(bound).unwrap(), Ok(id));
            assert!(!worker.is_finished());
            assert_eq!(hub.with_session(id, |_, _| Ok(())), Err("locked"));
            let next = hub.choose(Choice::Incognito).unwrap().id;
            hub.unlock(next, "", 1).unwrap();
            finish.send(()).unwrap();
            assert_eq!(worker.join().unwrap(), Err("locked"));
            timer.join().unwrap();
            assert!(hub.with_session(next, |_, _| Ok(())).is_ok());
        });
    }

    #[test]
    fn expired_session_cannot_be_revived_by_a_delayed_activity_event() {
        let hub = Hub::default();
        let id = hub.choose(Choice::Incognito).unwrap().id;
        hub.unlock(id, "", 1).unwrap();
        hub.state().unwrap().active.as_mut().unwrap().deadline = Instant::now();
        assert_eq!(hub.activity(id, 5), Err("locked"));
        assert_eq!(hub.with_session(id, |_, _| Ok(())), Err("locked"));
        assert_eq!(hub.wait_for_lock().unwrap(), id);
        assert!(hub.state().unwrap().active.is_none());
    }
}
