use std::sync::mpsc::{Sender, channel};

use escher_group::SearchBudget;
use escher_scene::PolygonTiling;

use crate::colourings::{ColouringSearch, Colourings};
use crate::error::Result;
use crate::news::NewsSender;
use crate::threads::spawn;
use crate::tiles::Arrangement;

#[derive(Clone, Debug)]
pub(crate) enum Search {
    Arrangement(PolygonTiling),
    Colourings(ColouringSearch),
}

#[derive(Debug)]
pub(crate) enum Finding {
    Arrangement(PolygonTiling, Arrangement),
    Colourings(ColouringSearch, Colourings),
}

impl Search {
    pub(crate) fn run(self, budget: SearchBudget) -> Finding {
        match self {
            Self::Arrangement(tiling) => {
                let arrangement = Arrangement::search(&tiling, budget);
                Finding::Arrangement(tiling, arrangement)
            }
            Self::Colourings(search) => {
                let colourings = search.run(budget);
                Finding::Colourings(search, colourings)
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct Searcher {
    work: Sender<Search>,
}

impl Searcher {
    pub(crate) fn start(sender: NewsSender) -> Result<Self> {
        let (work, searches) = channel::<Search>();
        spawn("search", move || {
            for search in searches {
                let finding = search.run(SearchBudget::DEFAULT);
                sender.tell(|news| news.finding = Some(finding));
            }
        })?;
        Ok(Self { work })
    }

    pub(crate) fn search(&self, search: Search) {
        drop(self.work.send(search));
    }
}
