//! Work done off the UI thread: listing folders, decoding photos, exporting, making thumbnails
//! and waiting for macOS to make Picha the app photos open in.
//! Each job hands what it finishes back to the window, which takes it in as it polls.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use rune::Waker;

use crate::error::Error;
use crate::library::Source;
use crate::library::thumbs::Deliver;
use crate::platform::imageio;

/// What a job hands back.
pub enum Done {
    Listed {
        source: Source,
        photos: io::Result<Vec<PathBuf>>,
    },
    /// A camera's photo ImageIO decoded.
    Decoded {
        path: PathBuf,
        photo: Result<imageio::Decoded, Error>,
    },
    Exported {
        to: PathBuf,
        result: Result<(), Error>,
    },
    Thumbnail {
        path: PathBuf,
        jpeg: Result<Vec<u8>, Error>,
    },
    MadeDefault {
        result: Result<(), Error>,
    },
}

/// The window's end of its jobs.
pub struct Work {
    outbox: Sender<Done>,
    inbox: Receiver<Done>,
    /// Redraws the window when a job is done, once the window is up to give it.
    waker: Option<Waker>,
}

impl Work {
    pub fn new() -> Self {
        let (outbox, inbox) = mpsc::channel();
        Self {
            outbox,
            inbox,
            waker: None,
        }
    }

    pub fn set_waker(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    /// Runs `job` on a thread of its own, and wakes the window when it's done.
    pub fn spawn(&self, job: impl FnOnce() -> Done + Send + 'static) {
        let deliver = self.deliver();
        std::thread::spawn(move || deliver(job()));
    }

    /// Where the thumbnail workers hand each thumbnail they make.
    pub fn thumbnails(&self) -> Deliver {
        let deliver = self.deliver();
        Arc::new(move |path, jpeg| deliver(Done::Thumbnail { path, jpeg }))
    }

    /// The next job done and not yet taken in, without waiting for one.
    pub fn next_done(&self) -> Option<Done> {
        self.inbox.try_recv().ok()
    }

    /// Hands what's done to the window and wakes it, returning false once there's no window
    /// to take it.
    fn deliver(&self) -> impl Fn(Done) -> bool + Send + Sync + 'static {
        let (outbox, waker) = (self.outbox.clone(), self.waker.clone());
        move |done| {
            let sent = outbox.send(done).is_ok();
            if sent && let Some(wake) = &waker {
                wake();
            }
            sent
        }
    }
}
