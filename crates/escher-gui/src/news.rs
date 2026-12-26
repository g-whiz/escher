use core::fmt;
use std::sync::Arc;

use crate::choices::Preview;
use crate::export::Outcome;
use crate::files::{self, Chosen};
use crate::mailbox::Mailbox;
use crate::outline::Trace;
use crate::painter::Frame;
use crate::project::{Opened, Saved};
use crate::recovery::Told;
use crate::ring::Layouts;
use crate::search::Finding;
use crate::session::Failure;
use crate::symmetry::Symmetry;
use crate::thumbnail::Thumbnail;

#[derive(Debug, Default)]
pub(crate) struct News {
    pub(crate) built: Option<(u64, Result<Symmetry, String>)>,
    pub(crate) frame: Option<Result<Frame, Failure>>,
    pub(crate) trace: Option<Trace>,
    pub(crate) layouts: Option<Layouts>,
    pub(crate) pictures: Vec<files::Opened>,
    pub(crate) finding: Option<Finding>,
    pub(crate) thumbnails: Vec<Thumbnail>,
    pub(crate) previews: Vec<Preview>,
    pub(crate) chosen: Option<Chosen>,
    pub(crate) progress: Option<u32>,
    pub(crate) exported: Option<Outcome>,
    pub(crate) saved: Option<Saved>,
    pub(crate) opened: Option<Opened>,
    pub(crate) recovery: Vec<Told>,
}

#[derive(Clone)]
pub(crate) struct NewsSender {
    news: Arc<Mailbox<News>>,
    announce: Arc<dyn Fn() + Send + Sync>,
}

impl fmt::Debug for NewsSender {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("NewsSender").finish_non_exhaustive()
    }
}

impl NewsSender {
    pub(crate) fn new(announce: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            news: Arc::default(),
            announce: Arc::new(announce),
        }
    }

    pub(crate) fn tell(&self, change: impl FnOnce(&mut News)) {
        if self.news.put(change) {
            (self.announce)();
        }
    }

    pub(crate) fn take(&self) -> News {
        self.news.take()
    }
}
