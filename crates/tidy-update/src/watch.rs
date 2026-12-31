//! Looking for updates again and again, for a program without a window.

use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use crate::{App, EVERY, Release, SOON, Updater, release};

/// The longest sleep: the time that a computer was asleep may not count.
const NAP: Duration = Duration::from_secs(600);

/// What the user wants, for a [`Watch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wanted {
    /// Look at all.
    pub automatic: bool,
    /// Offer pre-releases as well.
    pub preview: bool,
}

/// Looks for updates at the start and then [`EVERY`] few hours, on a thread of
/// its own. It only tells: installing is up to the app's window. It ends when
/// this is dropped.
///
/// For a program next to the app that is always there, such as the one with
/// the icon next to the clock. A window has its own [`Updater`].
pub struct Watch {
    wanted: Sender<Wanted>,
}

impl Watch {
    /// `tell` gets the newer release each time it is another one, and `None`
    /// when there is none any more, on the thread of the watch.
    pub fn start(app: App, wanted: Wanted, tell: impl FnMut(Option<&Release>) + Send + 'static) -> Self {
        // Without the cleaning of `Updater::new`: that is for the window.
        let updater = Updater::looking(app);
        Self::with(updater, wanted, EVERY, tell)
    }

    pub(crate) fn with(
        updater: Updater,
        wanted: Wanted,
        every: Duration,
        tell: impl FnMut(Option<&Release>) + Send + 'static,
    ) -> Self {
        let (send, changes) = channel();
        let mut tell = tell;
        let run = move || {
            let (mut updater, mut wanted) = (updater, wanted);
            let mut next = Instant::now();
            let mut told: Option<String> = None;
            loop {
                if wanted.automatic && Instant::now() >= next {
                    let wait = match release::list(&updater.app) {
                        Ok(releases) => {
                            updater.releases = releases;
                            every
                        }
                        Err(_) => SOON.min(every),
                    };
                    next = Instant::now() + wait;
                }
                let newer = updater.available(wanted.preview).filter(|_| wanted.automatic);
                let tag = newer.map(|r| r.tag.clone());
                if tag != told {
                    tell(newer);
                    told = tag;
                }
                let wait = match wanted.automatic {
                    true => next.saturating_duration_since(Instant::now()).min(NAP),
                    false => NAP,
                };
                match changes.recv_timeout(wait) {
                    Ok(now) => wanted = now,
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        };
        std::thread::spawn(run);
        Self { wanted: send }
    }

    /// The user wants something else now.
    pub fn want(&self, wanted: Wanted) {
        let _ = self.wanted.send(wanted);
    }
}
