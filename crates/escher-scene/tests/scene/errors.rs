use escher_scene::{ColouringChoice, ErrorKind};

use crate::common::arrangement_id;

fn missing_colouring(id: &str, existing: usize) -> String {
    ErrorKind::MissingColouring {
        colouring: ColouringChoice::Id(id.parse().expect("the id is valid")),
        existing,
    }
    .to_string()
}

fn missing_arrangement(id: &str, pictures: u32, existing: usize) -> String {
    ErrorKind::MissingArrangement {
        id: arrangement_id(id),
        pictures,
        existing,
    }
    .to_string()
}

#[test]
fn a_missing_colouring_counts_the_colourings_in_words() {
    assert_eq!(
        missing_colouring("3d", 3),
        "the colouring 3d does not exist, because the signature has 3 colourings with 3 colours"
    );
    assert_eq!(
        missing_colouring("2b", 1),
        "the colouring 2b does not exist, because the signature has 1 colouring with 2 colours"
    );
    assert_eq!(
        missing_colouring("1b", 0),
        "the colouring 1b does not exist, because the signature has no colouring with 1 colour"
    );
}

#[test]
fn a_missing_arrangement_counts_the_arrangements_in_words() {
    assert_eq!(
        missing_arrangement("12h", 1, 7),
        "the arrangement 12h does not exist, because the tiling has 7 arrangements with 1 picture"
    );
    assert_eq!(
        missing_arrangement("16b", 2, 1),
        "the arrangement 16b does not exist, because the tiling has 1 arrangement with 2 pictures"
    );
    assert_eq!(
        missing_arrangement("12a", 1, 0),
        "the tiling has no arrangement that puts one picture on every polygon"
    );
    assert_eq!(
        missing_arrangement("24a", 2, 0),
        "the tiling has no arrangement with 2 pictures"
    );
}

#[test]
fn a_stopped_search_names_what_it_looked_for() {
    assert_eq!(
        ErrorKind::ColouringSearchStopped {
            colouring: ColouringChoice::Parity
        }
        .to_string(),
        "the search for the colouring parity stopped at a limit before it found it"
    );
    assert_eq!(
        ErrorKind::ArrangementSearchStopped {
            id: arrangement_id("12a")
        }
        .to_string(),
        "the search for the arrangement 12a stopped at a limit before it found it"
    );
}

#[test]
fn a_missing_default_arrangement_counts_the_pictures_in_words() {
    let texts = |count| {
        [
            ErrorKind::NoArrangement {
                max_pictures: count,
            }
            .to_string(),
            ErrorKind::DefaultArrangementSearchStopped { pictures: count }.to_string(),
        ]
    };
    assert_eq!(
        texts(1),
        [
            "the tiling has no arrangement with at most 1 picture",
            "the search for the arrangements with 1 picture stopped at a limit"
        ]
    );
    assert_eq!(
        texts(3),
        [
            "the tiling has no arrangement with at most 3 pictures",
            "the search for the arrangements with 3 pictures stopped at a limit"
        ]
    );
}

#[test]
fn a_wrong_number_of_colours_gives_both_numbers() {
    assert_eq!(
        ErrorKind::PaintCount {
            needed: 2,
            given: 3
        }
        .to_string(),
        "the number of paints is 3, and the fill needs 2"
    );
    assert_eq!(
        ErrorKind::TooFewDefaultColours {
            needed: 13,
            available: 12
        }
        .to_string(),
        "the tiling needs 13 colours, more than the 12 default colours"
    );
}

#[test]
fn an_invalid_arrangement_index_and_a_library_error_have_a_text() {
    assert_eq!(
        ErrorKind::InvalidArrangementIndex { index: 14 }.to_string(),
        "no arrangement of the tiling can have the index 14"
    );
    assert_eq!(
        ErrorKind::InvalidPictureCount { pictures: 1 }.to_string(),
        "the arrangements with 1 picture cannot be searched"
    );
    assert_eq!(
        ErrorKind::Library.to_string(),
        "another crate of Escher reported an error"
    );
}
