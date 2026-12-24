use escher_group::{Colouring, ColouringsOfIndex};

/// Returns the entries of the coset table of a colouring, row by row.
///
/// Use this to store a colouring or an arrangement of pictures in a file, and
/// [`find_by_table`] to get it back. The coset table says how each side of the
/// fundamental domain permutes the colours, and it identifies the colouring
/// among all with the same number of colours on the same tiling. An id is only
/// a rank in the result of a search, so a program that orders its results
/// differently can give the same id to another colouring.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::SearchBudget;
/// use escher_scene::{colourings_with, table_entries};
///
/// let domain = FundamentalDomain::build(&"*732".parse()?)?;
/// let found = colourings_with(&domain, 2, SearchBudget::DEFAULT)?;
/// let colouring = found.list().first().ok_or("no colouring")?;
/// assert_eq!(table_entries(colouring), [1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn table_entries(colouring: &Colouring) -> Vec<u32> {
    rows(colouring).flatten().copied().collect()
}

/// Returns the colouring of a finished search whose coset table has the given
/// entries, or `None` when the search found none with them.
///
/// Use this to get back a colouring or an arrangement of pictures that
/// [`table_entries`] stored. Run the search for the number of colours of the
/// stored id first, with [`colourings_with`](crate::colourings_with) or
/// [`arrangements_of_index`](crate::arrangements_of_index). The entries are
/// only compared, so they can come from an untrusted file. After `None`, ask
/// [`ColouringsOfIndex::is_complete`] whether the search saw every colouring.
///
/// # Examples
///
/// ```
/// use escher_domain::FundamentalDomain;
/// use escher_group::SearchBudget;
/// use escher_scene::{ChosenColouring, colourings_with, find_by_table, table_entries};
///
/// let domain = FundamentalDomain::build(&"*442".parse()?)?;
/// let found = colourings_with(&domain, 4, SearchBudget::DEFAULT)?;
/// let stored = table_entries(&found.list()[3]);
/// let same = find_by_table(&found, &stored).ok_or("no colouring has the table")?;
/// assert_eq!(same.id().to_string(), "4d");
/// assert_eq!(ChosenColouring::from(same.clone()).choice().colours(), 4);
/// assert_eq!(find_by_table(&found, &[]), None);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn find_by_table<'found>(
    found: &'found ColouringsOfIndex,
    entries: &[u32],
) -> Option<&'found Colouring> {
    found
        .list()
        .iter()
        .find(|colouring| rows(colouring).flatten().eq(entries))
}

fn rows(colouring: &Colouring) -> impl Iterator<Item = &[u32]> {
    let table = colouring.table();
    (0..colouring.colours()).filter_map(|coset| table.row(coset))
}
