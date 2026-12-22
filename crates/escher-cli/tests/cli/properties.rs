use escher_cli::Status;
use escher_reference::structured_text;
use escher_signature::{Boundary, Geometry, Order, Signature};
use proptest::prelude::proptest;

use crate::common::{assert_png_header, output_path, path_text, run_args};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expected {
    InTheSet,
    Unsupported,
    OverALimit,
}

const FIXED_LIST: [(&str, Expected); 83] = [
    ("*732", Expected::InTheSet),
    ("*(100)32", Expected::InTheSet),
    ("*(100)(100)(100)", Expected::InTheSet),
    ("732", Expected::InTheSet),
    ("(100)(100)(100)", Expected::InTheSet),
    ("*2223", Expected::InTheSet),
    ("*(100)(100)(100)(100)", Expected::InTheSet),
    ("*22222222", Expected::InTheSet),
    (
        "*(100)(100)(100)(100)(100)(100)(100)(100)",
        Expected::InTheSet,
    ),
    ("2223", Expected::InTheSet),
    ("22222222", Expected::InTheSet),
    (
        "(100)(100)(100)(100)(100)(100)(100)(100)",
        Expected::InTheSet,
    ),
    ("o", Expected::InTheSet),
    ("2222", Expected::InTheSet),
    ("333", Expected::InTheSet),
    ("442", Expected::InTheSet),
    ("632", Expected::InTheSet),
    ("*2222", Expected::InTheSet),
    ("*333", Expected::InTheSet),
    ("*442", Expected::InTheSet),
    ("*632", Expected::InTheSet),
    ("2*22", Expected::InTheSet),
    ("3*3", Expected::InTheSet),
    ("4*2", Expected::InTheSet),
    ("22*", Expected::InTheSet),
    ("**", Expected::InTheSet),
    ("*x", Expected::InTheSet),
    ("22x", Expected::InTheSet),
    ("xx", Expected::InTheSet),
    ("*332", Expected::InTheSet),
    ("*432", Expected::InTheSet),
    ("*532", Expected::InTheSet),
    ("332", Expected::InTheSet),
    ("432", Expected::InTheSet),
    ("532", Expected::InTheSet),
    ("3*2", Expected::InTheSet),
    ("*222", Expected::InTheSet),
    ("*(100)22", Expected::InTheSet),
    ("222", Expected::InTheSet),
    ("(100)22", Expected::InTheSet),
    ("*22", Expected::InTheSet),
    ("*(100)(100)", Expected::InTheSet),
    ("22", Expected::InTheSet),
    ("(100)(100)", Expected::InTheSet),
    ("2*2", Expected::InTheSet),
    ("2*(50)", Expected::InTheSet),
    ("2*", Expected::InTheSet),
    ("(100)*", Expected::InTheSet),
    ("2x", Expected::InTheSet),
    ("(100)x", Expected::InTheSet),
    ("*", Expected::InTheSet),
    ("x", Expected::InTheSet),
    ("1", Expected::InTheSet),
    ("4*3", Expected::Unsupported),
    ("o2", Expected::Unsupported),
    ("xxx", Expected::Unsupported),
    ("***", Expected::Unsupported),
    ("*(inf)32", Expected::Unsupported),
    ("(inf)32", Expected::Unsupported),
    ("(inf)(inf)", Expected::Unsupported),
    ("(inf)*", Expected::Unsupported),
    ("(inf)x", Expected::Unsupported),
    ("*(inf)(inf)", Expected::Unsupported),
    ("22(inf)", Expected::Unsupported),
    ("2*(inf)", Expected::Unsupported),
    ("*22(inf)", Expected::Unsupported),
    ("*(inf)222", Expected::Unsupported),
    ("(inf)222", Expected::Unsupported),
    ("3*(inf)", Expected::Unsupported),
    ("(inf)(inf)(inf)(inf)", Expected::Unsupported),
    ("*(101)32", Expected::OverALimit),
    ("(101)32", Expected::OverALimit),
    ("*(101)222", Expected::OverALimit),
    ("(101)222", Expected::OverALimit),
    ("*(101)22", Expected::OverALimit),
    ("(101)22", Expected::OverALimit),
    ("*(101)(101)", Expected::OverALimit),
    ("(101)(101)", Expected::OverALimit),
    ("(101)*", Expected::OverALimit),
    ("(101)x", Expected::OverALimit),
    ("2*(51)", Expected::OverALimit),
    ("*222222222", Expected::OverALimit),
    ("222222222", Expected::OverALimit),
];

fn orders(signature: &Signature) -> Vec<Order> {
    let corners = signature
        .boundaries()
        .iter()
        .flat_map(Boundary::corner_orders);
    signature
        .cone_orders()
        .iter()
        .chain(corners)
        .copied()
        .collect()
}

fn is_supported(signature: &Signature) -> bool {
    match signature.geometry() {
        Geometry::Spherical => true,
        Geometry::Euclidean => signature.is_compact(),
        Geometry::Hyperbolic => {
            let one_boundary_without_cones =
                signature.boundaries().len() == 1 && signature.cone_orders().is_empty();
            signature.is_compact()
                && signature.handles() == 0
                && signature.crosscaps() == 0
                && (one_boundary_without_cones || signature.boundaries().is_empty())
                && orders(signature).len() >= 3
        }
    }
}

fn two_mirror_order(signature: &Signature) -> Option<u32> {
    match (signature.cone_orders(), signature.boundaries()) {
        ([cone], [boundary]) if cone.finite() == Some(2) => match boundary.corner_orders() {
            [corner] => corner.finite(),
            _ => None,
        },
        _ => None,
    }
}

fn oracle(signature: &Signature) -> Expected {
    if !is_supported(signature) {
        return Expected::Unsupported;
    }
    let orders = orders(signature);
    let over_a_limit = orders.len() > 8
        || match two_mirror_order(signature) {
            Some(order) => order > 50,
            None => orders
                .iter()
                .any(|order| order.finite().is_some_and(|order| order > 100)),
        };
    if over_a_limit {
        Expected::OverALimit
    } else {
        Expected::InTheSet
    }
}

fn assert_render_matches(text: &str, signature: &Signature, expected: Expected, directory: &str) {
    let output = output_path(directory);
    let outcome = run_args(&[
        "render",
        text,
        "--size",
        "8x8",
        "--samples",
        "1",
        "-o",
        path_text(&output),
    ]);
    let canonical = signature.to_string();
    match expected {
        Expected::InTheSet => {
            assert_eq!(
                outcome.status,
                Status::Success,
                "{text}: {}",
                outcome.stderr
            );
            assert_eq!(outcome.stdout, "", "{text}");
            assert_eq!(outcome.stderr, "", "{text}");
            assert_png_header(&output, 8, 8);
        }
        Expected::Unsupported => {
            assert_eq!(outcome.status, Status::Failure, "{text}");
            assert_eq!(outcome.stdout, "", "{text}");
            assert!(!output.exists(), "{text}");
            assert_eq!(
                outcome.stderr,
                format!(
                    "error: cannot render {canonical}: rendering this signature is not supported\n  caused by: cannot build fundamental domain: the signature {canonical} is not supported\n"
                ),
                "{text}"
            );
        }
        Expected::OverALimit => {
            assert_eq!(outcome.status, Status::Failure, "{text}");
            assert_eq!(outcome.stdout, "", "{text}");
            assert!(!output.exists(), "{text}");
            let mut lines = outcome.stderr.lines();
            assert_eq!(
                lines.next(),
                Some(format!("error: cannot render {canonical}").as_str()),
                "{text}"
            );
            let cause = lines.next().unwrap_or_default();
            assert!(
                cause.starts_with("  caused by: cannot build fundamental domain: "),
                "{text}: {}",
                outcome.stderr
            );
        }
    }
}

fn assert_generated_signature(text: &str) {
    let Ok(signature) = text.parse::<Signature>() else {
        return;
    };
    let expected = oracle(&signature);
    if signature.is_general_non_compact() {
        assert_eq!(expected, Expected::Unsupported, "{text}");
    }
    assert_render_matches(text, &signature, expected, "properties_generated");
}

proptest! {
    #[test]
    fn render_of_a_generated_signature_gives_the_outcome_of_the_oracle(text in structured_text()) {
        assert_generated_signature(&text);
    }
}

#[test]
fn render_of_each_signature_at_the_limits_gives_its_listed_outcome() {
    for (text, listed) in FIXED_LIST {
        let signature: Signature = text.parse().expect("the listed signature is valid");
        assert_eq!(oracle(&signature), listed, "{text}");
        if signature.is_general_non_compact() {
            assert_eq!(listed, Expected::Unsupported, "{text}");
        }
        assert_render_matches(text, &signature, listed, "properties_fixed_list");
    }
}
