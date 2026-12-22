use escher_domain::FundamentalDomain;
use escher_group::{ColouringId, SearchBudget};
use escher_render::{Fill, RenderOptions, Renderer, WholeFace};
use escher_scene::{ErrorKind, whole_face};
use escher_signature::Signature;

pub(crate) const ALL_MIRRORS: [bool; 3] = [true, true, true];

pub(crate) fn domain(text: &str) -> FundamentalDomain {
    let signature: Signature = text.parse().expect("the signature is valid");
    FundamentalDomain::build(&signature).expect("the signature has a domain")
}

pub(crate) fn budget(steps: u64) -> SearchBudget {
    SearchBudget::new(steps).expect("the budget is valid")
}

pub(crate) fn regular_face(text: &str) -> WholeFace {
    whole_face(&domain(text), [false, true, false]).expect("the tiling is regular")
}

pub(crate) fn several_faces(text: &str) -> WholeFace {
    whole_face(&domain(text), ALL_MIRRORS).expect("the whole face is built")
}

pub(crate) fn arrangement_id(text: &str) -> ColouringId {
    ColouringId::parse_arrangement(text).expect("the id is valid")
}

pub(crate) fn rendered(domain: &FundamentalDomain, fill: Fill) -> Vec<u8> {
    let options = RenderOptions::builder(fill)
        .size(48, 32)
        .samples(1)
        .build()
        .expect("the options are valid");
    Renderer::new(domain, options)
        .expect("the renderer is built")
        .render()
        .0
}

pub(crate) fn kind_of<T>(result: escher_scene::Result<T>) -> Result<T, ErrorKind> {
    result.map_err(|error| error.kind())
}
