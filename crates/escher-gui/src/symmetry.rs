use core::error::Error;
use core::fmt::Display;
use std::sync::Arc;

use escher_domain::{ErrorKind, FundamentalDomain};
use escher_group::SearchBudget;
use escher_render::{Colour, Fill, Masks, Paint};
use escher_scene::{ChosenColouring, ColouringChoice, RegularTiling, default_colours};
use escher_signature::Signature;

use crate::shape::TileShape;
use crate::slots::Pictures;

#[derive(Clone, Debug)]
pub(crate) struct Symmetry {
    pub(crate) signature: Signature,
    pub(crate) shape: TileShape,
    pub(crate) domain: Arc<FundamentalDomain>,
    pub(crate) colours: Vec<Colour>,
    pub(crate) pictures: Pictures,
    pub(crate) tilings: Vec<RegularTiling>,
    chosen: ChosenColouring,
    pub(crate) problem: Option<String>,
}

impl PartialEq for Symmetry {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            signature,
            shape,
            domain: _,
            colours: _,
            pictures: _,
            tilings: _,
            chosen: _,
            problem: _,
        } = self;
        (signature, shape) == (&other.signature, &other.shape)
    }
}

impl Symmetry {
    pub(crate) fn build(signature: Signature) -> Result<Self, String> {
        Self::build_with(signature, SearchBudget::DEFAULT)
    }

    fn build_with(signature: Signature, budget: SearchBudget) -> Result<Self, String> {
        let shape = TileShape::default_of(&signature);
        let built = FundamentalDomain::build_with(&signature, &shape.settings());
        let domain = built.map_err(|error| match error.kind() {
            ErrorKind::UnsupportedSignature => format!("Escher cannot draw {signature} yet."),
            _ => format!(
                "Escher cannot draw {signature}: {}.",
                reason(&error, "cannot build fundamental domain: ")
            ),
        })?;
        let (chosen, mut problem) = match ChosenColouring::default_for(&domain, budget) {
            Ok(chosen) => (chosen, None),
            Err(error) => (ColouringChoice::One.into(), Some(explained(&error))),
        };
        let colours = default_colours(chosen.choice().colours())
            .map_err(|error| format!("Escher cannot colour {signature}: {}.", explained(&error)))?;
        let chosen = chosen.clone().resolved(&domain, budget).unwrap_or(chosen);
        let pictures = shown_pictures(&domain, &chosen, budget);
        let tilings = RegularTiling::all(&domain).unwrap_or_else(|error| {
            problem.get_or_insert(explained(&error));
            Vec::new()
        });
        Ok(Self {
            signature,
            shape,
            domain: Arc::new(domain),
            colours,
            pictures,
            tilings,
            chosen,
            problem,
        })
    }

    pub(crate) fn reshaped(&self, shape: TileShape) -> Result<Self, String> {
        let domain = FundamentalDomain::build_with(&self.signature, &shape.settings())
            .map_err(|error| sentence(&reason(&error, "cannot build fundamental domain: ")))?;
        Ok(Self {
            shape,
            pictures: shown_pictures(&domain, &self.chosen, SearchBudget::DEFAULT),
            domain: Arc::new(domain),
            ..self.clone()
        })
    }

    pub(crate) fn fill(&self, paints: Vec<Paint>) -> Result<Fill, String> {
        self.chosen
            .clone()
            .fill(&self.domain, paints, SearchBudget::DEFAULT)
            .map_err(|error| explained(&error))
    }
}

fn shown_pictures(
    domain: &FundamentalDomain,
    chosen: &ChosenColouring,
    budget: SearchBudget,
) -> Pictures {
    let colouring = chosen.clone().resolve(domain, budget);
    if colouring.is_ok_and(|colouring| Masks::new(domain, &colouring).is_ok()) {
        Pictures::Shown
    } else {
        Pictures::Refused
    }
}

pub(crate) fn counted(count: impl Copy + Display + PartialEq + From<u8>, thing: &str) -> String {
    let end = if count == 1.into() { "" } else { "s" };
    format!("{count} {thing}{end}")
}

pub(crate) fn explained(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        text.push_str(": ");
        text.push_str(&error.to_string());
        cause = error.source();
    }
    text
}

pub(crate) fn reason(error: &dyn Error, start: &str) -> String {
    let text = explained(error);
    text.strip_prefix(start)
        .map_or_else(|| text.clone(), str::to_owned)
}

pub(crate) fn sentence(reason: &str) -> String {
    let mut letters = reason.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    format!("{}{}.", first.unwrap_or_default(), letters.as_str())
}

#[cfg(test)]
mod tests {
    use escher_group::SearchBudget;
    use escher_render::{Fill, Paint};

    use super::Symmetry;
    use crate::slots::Pictures;

    fn build(text: &str, budget: SearchBudget) -> Result<Symmetry, String> {
        Symmetry::build_with(text.parse().expect("the signature is valid"), budget)
    }

    #[test]
    fn build_takes_the_default_colouring() {
        for (text, colours) in [("*642", 2), ("642", 2), ("732", 1), ("1", 1)] {
            let symmetry = build(text, SearchBudget::DEFAULT).expect(text);
            assert_eq!(symmetry.colours.len(), colours, "{text}");
            assert_eq!(symmetry.problem, None, "{text}");
        }
    }

    #[test]
    fn build_tells_which_symmetries_take_pictures() {
        for (text, shown) in [
            ("*642", true),
            ("732", true),
            ("*442", true),
            ("22x", true),
            ("532", true),
            ("*222", false),
            ("*55", false),
            ("1", false),
        ] {
            let symmetry = build(text, SearchBudget::DEFAULT).expect(text);
            assert_eq!(symmetry.pictures == Pictures::Shown, shown, "{text}");
        }
    }

    #[test]
    fn build_shows_one_colour_and_the_reason_when_the_search_stops() {
        let budget = SearchBudget::new(1).expect("one step is allowed");
        let symmetry = build("642", budget).expect("the domain exists");
        assert_eq!(symmetry.colours.len(), 1);
        let paints = symmetry.colours.iter().copied().map(Paint::Solid).collect();
        assert!(matches!(symmetry.fill(paints), Ok(Fill::One(_))));
        assert!(symmetry.problem.is_some());
    }

    #[test]
    fn build_names_the_signature_that_it_cannot_draw() {
        let problem = |text| build(text, SearchBudget::DEFAULT).err();
        assert_eq!(
            problem("4*3").as_deref(),
            Some("Escher cannot draw 4*3 yet.")
        );
        assert_eq!(
            problem("*(101)32").as_deref(),
            Some("Escher cannot draw *(101)32: order 101 is larger than 100.")
        );
    }
}
