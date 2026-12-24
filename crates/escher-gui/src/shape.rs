use std::sync::Arc;

use escher_domain::{ParameterKind, ParameterSpec, ShapeParameters, parameters};
use escher_signature::Signature;

const DECIMALS: f64 = 1000.0;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TileShape {
    parameters: Arc<[ParameterSpec]>,
    values: Vec<f64>,
}

impl TileShape {
    pub(crate) fn default_of(signature: &Signature) -> Self {
        Self::defaults(parameters(signature).into())
    }

    fn defaults(parameters: Arc<[ParameterSpec]>) -> Self {
        let values = parameters
            .iter()
            .map(|parameter| rounded(parameter, parameter.default_value()))
            .collect();
        Self { parameters, values }
    }

    pub(crate) fn with_values(signature: &Signature, values: &[f64]) -> Self {
        Self {
            parameters: parameters(signature).into(),
            values: values.to_vec(),
        }
    }

    pub(crate) fn reset(&self) -> Self {
        Self::defaults(Arc::clone(&self.parameters))
    }

    pub(crate) fn with(&self, index: usize, value: f64) -> Option<Self> {
        let parameter = self.parameters.get(index)?;
        let mut changed = self.clone();
        *changed.values.get_mut(index)? = rounded(parameter, value);
        Some(changed)
    }

    pub(crate) fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    pub(crate) fn values(&self) -> &[f64] {
        &self.values
    }

    pub(crate) fn settings(&self) -> ShapeParameters {
        let mut settings = ShapeParameters::new();
        for (parameter, &value) in self.parameters.iter().zip(&self.values) {
            settings.set(parameter.name(), value);
        }
        settings
    }
}

fn rounded(parameter: &ParameterSpec, value: f64) -> f64 {
    let value = (DECIMALS * value).round() / DECIMALS + 0.0;
    value.clamp(parameter.minimum(), parameter.maximum())
}

pub(crate) fn position(parameter: &ParameterSpec, value: f64) -> f64 {
    match parameter.kind() {
        ParameterKind::Aspect => value.log2(),
        ParameterKind::Skew | ParameterKind::CornerPair(_) | ParameterKind::Slice(_) => value,
    }
}

pub(crate) fn value_at(parameter: &ParameterSpec, position: f64) -> f64 {
    match parameter.kind() {
        ParameterKind::Aspect => position.exp2(),
        ParameterKind::Skew | ParameterKind::CornerPair(_) | ParameterKind::Slice(_) => position,
    }
}

pub(crate) fn labels(parameters: &[ParameterSpec]) -> Vec<String> {
    let words = || parameters.iter().map(|parameter| word(parameter.kind()));
    words()
        .map(|(word, number)| match number {
            Some(number) if words().filter(|(other, _)| *other == word).count() > 1 => {
                format!("{word} {number}")
            }
            _ => word.to_owned(),
        })
        .collect()
}

fn word(kind: ParameterKind) -> (&'static str, Option<u8>) {
    match kind {
        ParameterKind::Aspect => ("Proportions", None),
        ParameterKind::Skew => ("Slant", None),
        ParameterKind::CornerPair(number) => ("Side", Some(number)),
        ParameterKind::Slice(number) => ("Width", Some(number)),
    }
}

#[cfg(test)]
mod tests {
    use super::{TileShape, labels, position, value_at};

    fn shape(text: &str) -> TileShape {
        TileShape::default_of(&text.parse().expect("the signature is valid"))
    }

    #[test]
    fn labels_number_only_what_occurs_more_than_once() {
        for (text, expected) in [
            ("*2222", vec!["Proportions"]),
            ("o", vec!["Proportions", "Slant"]),
            ("*3333", vec!["Width"]),
            ("*22222", vec!["Side 1", "Side 2"]),
            (
                "*22222222",
                vec!["Side 1", "Side 2", "Side 3", "Side 4", "Width"],
            ),
            ("*642", vec![]),
        ] {
            assert_eq!(labels(shape(text).parameters()), expected, "{text}");
        }
    }

    #[test]
    fn values_have_three_decimals_and_stay_in_the_range() {
        let torus = shape("o");
        for (index, value, expected) in [
            (0, 1.234_56, 1.235),
            (0, 100.0, 8.0),
            (0, -1.0, 0.125),
            (1, -0.000_1, 0.0),
            (1, 0.7, 0.5),
        ] {
            let changed = torus.with(index, value).expect("the parameter exists");
            assert_eq!(changed.values()[index].to_string(), expected.to_string());
        }
        assert_eq!(torus.with(2, 1.0), None);
        let changed = torus.with(0, 2.0).expect("the parameter exists");
        assert_ne!(changed, torus);
        assert_eq!(changed.reset(), torus);
    }

    #[test]
    fn slider_has_the_default_proportions_in_the_middle_and_gives_each_value_back() {
        let torus = shape("o");
        let [aspect, skew] = torus.parameters() else {
            panic!("a torus has two parameters");
        };
        let ends = [aspect.minimum(), aspect.maximum()].map(|value| position(aspect, value));
        assert!((ends[0] + ends[1]).abs() < 1.0e-9);
        assert!(position(aspect, aspect.default_value()).abs() < 1.0e-9);
        for (index, parameter, value) in [(0, aspect, 0.31), (0, aspect, 7.77), (1, skew, -0.123)] {
            let back = value_at(parameter, position(parameter, value));
            let shape = torus.with(index, back).expect("the parameter exists");
            assert_eq!(shape.values().get(index), Some(&value));
        }
    }
}
