use std::fs;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};

#[derive(Debug, Clone)]
pub enum HotReloadEvent {
    Reloaded,
    WatcherError(String),
}

pub struct AssetWatcher {
    _watcher: Option<RecommendedWatcher>,
    rx: Receiver<HotReloadEvent>,
    pending_since: Option<Instant>,
    debounce: Duration,
}

impl AssetWatcher {
    pub fn start(dir: &Path) -> Self {
        let (tx, rx) = mpsc::channel();
        let _ = fs::create_dir_all(dir);

        let watcher_tx = tx.clone();
        let watcher_res =
            notify::recommended_watcher(move |res: notify::Result<Event>| match res {
                Ok(event) => {
                    let relevant = event.paths.iter().any(|p| {
                        matches!(
                            p.extension().and_then(|s| s.to_str()).map(|s| s.to_ascii_lowercase()),
                            Some(ref ext) if ext == "png" || ext == "json"
                        )
                    });
                    if relevant || event.paths.is_empty() {
                        let _ = watcher_tx.send(HotReloadEvent::Reloaded);
                    }
                }
                Err(err) => {
                    let _ = watcher_tx.send(HotReloadEvent::WatcherError(err.to_string()));
                }
            });

        let watcher = match watcher_res {
            Ok(mut w) => {
                if let Err(err) = w.watch(dir, RecursiveMode::Recursive) {
                    log::warn!("Hot-reload watch failed on {}: {err}", dir.display());
                    let _ = tx.send(HotReloadEvent::WatcherError(err.to_string()));
                    None
                } else {
                    log::info!("Hot-reload watching {}", dir.display());
                    Some(w)
                }
            }
            Err(err) => {
                log::warn!("Failed to initialize filesystem watcher: {err}");
                let _ = tx.send(HotReloadEvent::WatcherError(err.to_string()));
                None
            }
        };

        Self {
            _watcher: watcher,
            rx,
            pending_since: None,
            debounce: Duration::from_millis(250),
        }
    }

    pub fn poll(&mut self) -> Option<HotReloadEvent> {
        let mut last_err = None;
        while let Ok(evt) = self.rx.try_recv() {
            match evt {
                HotReloadEvent::Reloaded => {
                    self.pending_since = Some(Instant::now());
                }
                HotReloadEvent::WatcherError(msg) => {
                    last_err = Some(msg);
                }
            }
        }
        if let Some(msg) = last_err {
            return Some(HotReloadEvent::WatcherError(msg));
        }
        if let Some(ts) = self.pending_since
            && ts.elapsed() >= self.debounce
        {
            self.pending_since = None;
            return Some(HotReloadEvent::Reloaded);
        }
        None
    }
}
