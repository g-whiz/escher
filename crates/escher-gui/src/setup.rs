use escher_render::{HyperbolicModel, View};

use crate::look::Look;
use crate::page::Page;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Setup {
    pub(crate) look: Look,
    pub(crate) view: View,
    pub(crate) model: HyperbolicModel,
    pub(crate) page: Page,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            look: Look::DEFAULT,
            view: View::HOME,
            model: HyperbolicModel::Disk,
            page: Page::default(),
        }
    }
}
