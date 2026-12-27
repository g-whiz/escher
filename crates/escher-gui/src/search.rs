use std::sync::mpsc::{Sender, channel};

use escher_group::{ColouringsOfIndex, SearchBudget};

use crate::choices::{ChoiceSearch, Choices};
use crate::error::Result;
use crate::news::NewsSender;
use crate::threads::spawn;

#[derive(Debug)]
pub(crate) struct Finding {
    pub(crate) search: ChoiceSearch,
    pub(crate) choices: Choices,
    pub(crate) found: Option<ColouringsOfIndex>,
}

impl Finding {
    pub(crate) fn of(search: ChoiceSearch, budget: SearchBudget) -> Self {
        let (choices, found) = search.run(budget);
        Self {
            search,
            choices,
            found,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Searcher {
    work: Sender<ChoiceSearch>,
}

impl Searcher {
    pub(crate) fn start(sender: NewsSender) -> Result<Self> {
        let (work, searches) = channel::<ChoiceSearch>();
        spawn("search", move || {
            for search in searches {
                let finding = Finding::of(search, SearchBudget::DEFAULT);
                sender.tell(|news| news.finding = Some(finding));
            }
        })?;
        Ok(Self { work })
    }

    pub(crate) fn search(&self, search: ChoiceSearch) {
        drop(self.work.send(search));
    }
}
