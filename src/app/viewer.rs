//! Being the app photos open in. Picha asks the once, the first time it runs from Applications
//! while photos open in another app, and the app menu offers it from then on. macOS keeps the
//! choice, and Picha never makes it unasked.

use std::time::Duration;

use rune::Tx;

use super::App;
use super::work::Done;
use crate::error::Error;
use crate::i18n::t;
use crate::platform::appkit::{self, PHOTO_TYPES, Viewer};

/// How long macOS has to answer for each kind of photo, which may be after asking the user.
const ANSWER_WITHIN: Duration = Duration::from_secs(300);

impl App {
    /// Asks whether photos should open in Picha, if they open in another app and it's never
    /// asked before.
    pub fn offer_default(&mut self, tx: &mut Tx) {
        if self.viewer != Viewer::Another || appkit::offered_default() {
            return;
        }
        appkit::note_offered_default();
        if appkit::ask_to_be_default() {
            self.make_default(tx);
        }
    }

    /// Has macOS open every kind of photo Picha views in Picha, which has to be in Applications
    /// for it.
    pub fn make_default(&mut self, tx: &mut Tx) {
        if self.viewer == Viewer::Uninstalled {
            self.tell(t!("notice.not_in_applications", app = crate::NAME), tx);
            return;
        }
        let answers = appkit::make_default_viewer();
        self.making_default = true;
        self.work.spawn(move || {
            let result = PHOTO_TYPES
                .iter()
                .map(|_| {
                    answers
                        .recv_timeout(ANSWER_WITHIN)
                        .unwrap_or(Err(Error::NotDefault(None)))
                })
                .find(Result::is_err)
                .unwrap_or(Ok(()));
            Done::MadeDefault { result }
        });
    }

    /// Says how asking macOS went, once it's answered for every kind of photo.
    pub(super) fn made_default(&mut self, result: Result<(), Error>, tx: &mut Tx) -> bool {
        self.making_default = false;
        self.viewer = appkit::viewer();
        let notice = match result {
            Ok(()) => t!("notice.made_default", app = crate::NAME),
            Err(why) => t!("notice.default_failed", app = crate::NAME, reason = why),
        };
        self.tell(notice, tx);
        true
    }

    /// Looks again at which app photos open in as the window comes to the front: it may have
    /// been changed in Finder meanwhile.
    pub fn focused(&mut self, focused: bool, _tx: &mut Tx) {
        if focused {
            self.viewer = appkit::viewer();
            self.sync_menu();
        }
    }

    #[cfg(test)]
    pub fn viewer(&self) -> Viewer {
        self.viewer
    }
}
