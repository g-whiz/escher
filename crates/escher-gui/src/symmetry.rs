use core::error::Error;
use std::sync::Arc;

use escher_domain::{ErrorKind, FundamentalDomain};
use escher_group::SearchBudget;
use escher_render::{Fill, Paint};
use escher_scene::{ChosenColouring, ColouringChoice, default_colours};
use escher_signature::Signature;

#[derive(Clone, Debug)]
pub(crate) struct Symmetry {
    pub(crate) signature: Signature,
    pub(crate) domain: Arc<FundamentalDomain>,
    pub(crate) fill: Fill,
    pub(crate) colours: u32,
    pub(crate) problem: Option<String>,
}

impl Symmetry {
    pub(crate) fn build(signature: Signature) -> Result<Self, String> {
        Self::build_with(signature, SearchBudget::DEFAULT)
    }

    fn build_with(signature: Signature, budget: SearchBudget) -> Result<Self, String> {
        let domain = FundamentalDomain::build(&signature).map_err(|error| match error.kind() {
            ErrorKind::UnsupportedSignature => format!("Escher cannot draw {signature} yet."),
            _ => format!(
                "Escher cannot draw {signature}: {}.",
                reason(&error, "cannot build fundamental domain: ")
            ),
        })?;
        let (chosen, problem) = match ChosenColouring::default_for(&domain, budget) {
            Ok(chosen) => (chosen, None),
            Err(error) => (ColouringChoice::One.into(), Some(explained(&error))),
        };
        let colours = chosen.choice().colours();
        let fill = default_colours(colours)
            .and_then(|paints| {
                let paints = paints.into_iter().map(Paint::Solid).collect();
                chosen.fill(&domain, paints, budget)
            })
            .map_err(|error| format!("Escher cannot colour {signature}: {}.", explained(&error)))?;
        Ok(Self {
            signature,
            domain: Arc::new(domain),
            fill,
            colours,
            problem,
        })
    }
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

#[cfg(test)]
mod tests {
    use escher_group::SearchBudget;
    use escher_render::Fill;

    use super::Symmetry;

    fn build(text: &str, budget: SearchBudget) -> Result<Symmetry, String> {
        Symmetry::build_with(text.parse().expect("the signature is valid"), budget)
    }

    #[test]
    fn build_takes_the_default_colouring() {
        for (text, colours) in [("*642", 2), ("642", 2), ("732", 1), ("1", 1)] {
            let symmetry = build(text, SearchBudget::DEFAULT).expect(text);
            assert_eq!(symmetry.colours, colours, "{text}");
            assert_eq!(symmetry.problem, None, "{text}");
        }
    }

    #[test]
    fn build_shows_one_colour_and_the_reason_when_the_search_stops() {
        let budget = SearchBudget::new(1).expect("one step is allowed");
        let symmetry = build("642", budget).expect("the domain exists");
        assert_eq!(symmetry.colours, 1);
        assert!(matches!(symmetry.fill, Fill::One(_)));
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
