use escher_group::SearchBudget;
use escher_render::{Colour, CosetFill, Fill, Image, Paint, PicturePlacement, encode_png};
use escher_scene::{ChosenColouring, ColouringChoice, ErrorKind, colourings_with, default_colours};

use crate::common::{budget, domain, kind_of, rendered};

fn id(text: &str) -> ColouringChoice {
    ColouringChoice::Id(text.parse().expect("the id is valid"))
}

fn resolved(signature: &str, choice: ColouringChoice, steps: u64) -> Result<String, ErrorKind> {
    kind_of(ChosenColouring::from(choice).resolve(&domain(signature), budget(steps)))
        .map(|colouring| colouring.id().to_string())
}

fn default_choice(signature: &str, steps: u64) -> Result<ColouringChoice, ErrorKind> {
    kind_of(ChosenColouring::default_for(
        &domain(signature),
        budget(steps),
    ))
    .map(|chosen| chosen.choice())
}

fn solid_paints(count: u32) -> Vec<Paint> {
    default_colours(count)
        .expect("there are enough default colours")
        .into_iter()
        .map(Paint::Solid)
        .collect()
}

fn solid_fill(signature: &str, choice: ColouringChoice, steps: u64) -> Result<Fill, ErrorKind> {
    kind_of(ChosenColouring::from(choice).fill(
        &domain(signature),
        solid_paints(choice.colours()),
        budget(steps),
    ))
}

#[test]
fn resolve_finds_an_id_and_names_one_that_does_not_exist() {
    assert_eq!(resolved("22", id("2a"), 10_000), Ok("2a".to_owned()));
    assert_eq!(
        resolved("22", id("2b"), 10_000),
        Err(ErrorKind::MissingColouring {
            colouring: id("2b"),
            existing: 1
        })
    );
}

#[test]
fn resolve_claims_nothing_when_the_search_stops_at_a_limit() {
    for (signature, colouring) in [
        ("*632", id("2a")),
        ("442", ColouringChoice::Parity),
        ("442", ColouringChoice::One),
    ] {
        assert_eq!(
            resolved(signature, colouring, 1),
            Err(ErrorKind::ColouringSearchStopped { colouring }),
            "{signature} {colouring}"
        );
    }
}

#[test]
fn resolve_reads_one_and_1a_as_the_trivial_colouring_on_every_domain() {
    for signature in ["*632", "632", "1"] {
        for choice in [ColouringChoice::One, id("1a")] {
            assert_eq!(
                resolved(signature, choice, 10_000_000),
                Ok("1a".to_owned()),
                "{signature} {choice}"
            );
        }
    }
}

#[test]
fn resolve_searches_for_parity_also_where_every_side_reverses() {
    assert_eq!(
        resolved("*632", ColouringChoice::Parity, 10_000_000),
        Ok("2a".to_owned())
    );
}

#[test]
fn resolve_refuses_an_id_above_the_index_limit() {
    let choice = ColouringChoice::Id(crate::common::arrangement_id("84a"));
    let error = ChosenColouring::from(choice)
        .resolve(&domain("*632"), SearchBudget::DEFAULT)
        .expect_err("84 colours are above the limit");
    assert_eq!(error.kind(), ErrorKind::Library);
    assert_eq!(error.to_string(), "cannot find colouring");
    assert_eq!(
        error.into_source().map(|source| source.to_string()),
        Some("cannot search subgroups: the index limit 84 is not between 1 and 64".to_owned())
    );
}

#[test]
fn default_for_is_parity_without_a_search_on_an_all_reversing_domain() {
    for signature in ["*632", "*2222", "*532", "*", "x"] {
        assert_eq!(
            default_choice(signature, 1),
            Ok(ColouringChoice::Parity),
            "{signature}"
        );
    }
}

#[test]
fn default_for_is_parity_where_a_valid_colouring_with_two_colours_exists() {
    for signature in ["442", "2222", "o", "4*2", "22*"] {
        assert_eq!(
            default_choice(signature, 10_000_000),
            Ok(ColouringChoice::Parity),
            "{signature}"
        );
    }
}

#[test]
fn default_for_is_one_where_no_valid_colouring_with_two_colours_exists() {
    for signature in ["1", "632", "3*3", "732", "532"] {
        assert_eq!(
            default_choice(signature, 10_000_000),
            Ok(ColouringChoice::One),
            "{signature}"
        );
    }
}

#[test]
fn default_for_fails_when_its_search_stops_at_a_limit() {
    assert_eq!(
        default_choice("442", 1),
        Err(ErrorKind::ColouringSearchStopped {
            colouring: ColouringChoice::Parity
        })
    );
}

#[test]
fn the_default_parity_is_drawn_without_a_second_search() {
    let domain = domain("442");
    let chosen = ChosenColouring::default_for(&domain, SearchBudget::DEFAULT)
        .expect("the search of 442 completes");
    assert_eq!(chosen.choice(), ColouringChoice::Parity);
    let found = chosen.clone().resolve(&domain, budget(1));
    assert_eq!(
        kind_of(found).map(|colouring| colouring.id().to_string()),
        Ok("2a".to_owned())
    );
    let fill = kind_of(chosen.fill(&domain, solid_paints(2), budget(1)));
    assert!(matches!(fill, Ok(Fill::Cosets(_))), "{fill:?}");
}

#[test]
fn fill_draws_solid_paints_without_a_search_where_none_is_needed() {
    for signature in ["*632", "632"] {
        for choice in [ColouringChoice::One, id("1a")] {
            let fill = solid_fill(signature, choice, 1);
            assert!(matches!(fill, Ok(Fill::One(_))), "{signature} {choice}");
        }
    }
    let fill = solid_fill("*632", ColouringChoice::Parity, 1);
    assert!(matches!(fill, Ok(Fill::Parity(_))), "{fill:?}");
}

#[test]
fn fill_draws_parity_by_cosets_on_a_domain_with_a_side_that_keeps_orientation() {
    let fill = solid_fill("442", ColouringChoice::Parity, 10_000_000);
    assert!(matches!(fill, Ok(Fill::Cosets(_))), "{fill:?}");
}

#[test]
fn fill_of_parity_fails_where_no_valid_colouring_with_two_colours_exists() {
    let colouring = ColouringChoice::Parity;
    assert_eq!(
        solid_fill("632", colouring, 10_000_000),
        Err(ErrorKind::MissingColouring {
            colouring,
            existing: 0
        })
    );
    assert_eq!(
        solid_fill("442", colouring, 1),
        Err(ErrorKind::ColouringSearchStopped { colouring })
    );
}

#[test]
fn fill_compares_the_number_of_paints_before_the_search() {
    let choice = id("12a");
    let fill = ChosenColouring::from(choice).fill(&domain("3333"), solid_paints(1), budget(1));
    assert_eq!(
        kind_of(fill),
        Err(ErrorKind::PaintCount {
            needed: 12,
            given: 1
        })
    );
}

#[test]
fn the_coset_fill_of_one_colour_draws_the_bytes_of_one() {
    let colour = Colour::from_srgb8(0x91, 0x36, 0x71);
    for text in ["*732", "732", "*2222"] {
        let domain = domain(text);
        let one = rendered(&domain, Fill::One(colour));
        for choice in [ColouringChoice::One, id("1a")] {
            let colouring = ChosenColouring::from(choice)
                .resolve(&domain, SearchBudget::DEFAULT)
                .expect("the trivial colouring is found");
            let fill = CosetFill::new(&domain, colouring, vec![Paint::Solid(colour)])
                .expect("the fill is built");
            assert_eq!(
                rendered(&domain, Fill::Cosets(fill)),
                one,
                "{text} {choice}"
            );
        }
    }
}

#[test]
fn fill_refuses_the_colouring_that_default_for_found_on_another_domain() {
    let chosen = ChosenColouring::default_for(&domain("442"), SearchBudget::DEFAULT)
        .expect("the search of 442 completes");
    let error = chosen
        .fill(&domain("732"), solid_paints(2), SearchBudget::DEFAULT)
        .expect_err("732 has no colouring with two colours");
    assert_eq!(error.kind(), ErrorKind::Library);
    assert!(
        error
            .into_source()
            .is_some_and(|source| source.is::<escher_render::Error>())
    );
}

#[test]
fn a_resolved_choice_draws_the_same_fills_without_another_search() {
    for (text, choice) in [
        ("*732", ColouringChoice::Parity),
        ("442", ColouringChoice::Parity),
        ("732", ColouringChoice::One),
    ] {
        let domain = domain(text);
        let chosen = ChosenColouring::from(choice);
        let resolved = chosen
            .clone()
            .resolved(&domain, SearchBudget::DEFAULT)
            .expect("the colouring is found");
        assert_eq!(resolved.choice(), choice, "{text}");
        let file = encode_png(1, 1, &[200, 30, 40]).expect("the picture is encoded");
        let placed = Paint::Placed {
            image: Image::decode_png(file.as_slice()).expect("the picture is decoded"),
            placement: PicturePlacement::default(),
            backing: None,
        };
        let mut pictured = solid_paints(choice.colours());
        pictured[0] = placed;
        for paints in [solid_paints(choice.colours()), pictured] {
            let expected = kind_of(chosen.clone().fill(
                &domain,
                paints.clone(),
                SearchBudget::DEFAULT,
            ));
            let found = kind_of(resolved.clone().fill(&domain, paints, budget(1)));
            assert!(expected.is_ok(), "{text}");
            assert_eq!(found, expected, "{text}");
        }
    }
}

#[test]
fn listed_colouring_fills_like_its_id_without_a_search() {
    for (signature, colours, ids) in [
        ("*442", 1, vec!["1a"]),
        ("*442", 2, vec!["2a"]),
        ("*442", 3, vec![]),
        ("o", 3, vec!["3a", "3b"]),
        ("o", 4, vec!["4a", "4b", "4c", "4d", "4e"]),
    ] {
        let domain = domain(signature);
        let found = colourings_with(&domain, colours, SearchBudget::DEFAULT);
        let found = found.expect("the search runs");
        assert!(found.is_complete());
        let listed: Vec<_> = found
            .list()
            .iter()
            .map(|each| each.id().to_string())
            .collect();
        assert_eq!(listed, ids, "{signature}");
        for colouring in found.list() {
            let choice = ColouringChoice::Id(colouring.id());
            let chosen = ChosenColouring::from(colouring.clone());
            assert_eq!(chosen.choice(), choice);
            assert_eq!(
                kind_of(chosen.fill(&domain, solid_paints(colours), budget(1))),
                solid_fill(signature, choice, 10_000_000),
                "{signature} {choice}"
            );
        }
    }
}

#[test]
fn stopped_search_lists_nothing_and_is_not_complete() {
    let found = colourings_with(&domain("o"), 4, budget(1)).expect("the search runs");
    assert!(found.list().is_empty() && !found.is_complete());
    let refused = colourings_with(&domain("o"), 0, budget(1));
    assert_eq!(kind_of(refused), Err(ErrorKind::Library));
}
