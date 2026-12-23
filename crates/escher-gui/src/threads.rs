use std::thread::JoinHandle;
#[cfg(test)]
use std::time::Duration;

use crate::error::{Error, Result};

#[cfg(test)]
pub(crate) const PATIENCE: Duration = Duration::from_secs(300);

pub(crate) fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(work)
        .map_err(Error::threads)
}
