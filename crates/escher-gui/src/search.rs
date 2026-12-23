use std::sync::mpsc::{Sender, channel};

use escher_group::SearchBudget;
use escher_scene::RegularTiling;

use crate::error::Result;
use crate::news::NewsSender;
use crate::threads::spawn;
use crate::tiles::Arrangement;

#[derive(Debug)]
pub(crate) struct Searcher {
    work: Sender<RegularTiling>,
}

impl Searcher {
    pub(crate) fn start(sender: NewsSender) -> Result<Self> {
        let (work, tilings) = channel::<RegularTiling>();
        spawn("search", move || {
            for tiling in tilings {
                let arrangement = Arrangement::search(&tiling, SearchBudget::DEFAULT);
                sender.tell(|news| news.arrangement = Some((tiling, arrangement)));
            }
        })?;
        Ok(Self { work })
    }

    pub(crate) fn search(&self, tiling: RegularTiling) {
        drop(self.work.send(tiling));
    }
}
