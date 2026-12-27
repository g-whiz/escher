use std::collections::BTreeSet;

use escher_project::Project;
use proptest::prelude::*;
use regex::Regex;
use serde_json::{Map, Value, json};

use crate::common::{
    Entry, TEXT, archive, coloured_project, entries, kept_upright_project, opened, plain_project,
    polygon_project, ring_project, several_upright_project, text_of, upright_project, written,
};
use crate::round_trips::projects;

const SCHEMA: &str = include_str!("../../project.schema.json");

struct Schema {
    root: Value,
    used: BTreeSet<String>,
}

impl Schema {
    fn new() -> Self {
        Self {
            root: serde_json::from_str(SCHEMA).expect("the schema is JSON"),
            used: BTreeSet::new(),
        }
    }

    fn accepts(&mut self, value: &Value) -> bool {
        self.fits(&self.root.clone(), value)
    }

    fn fits(&mut self, schema: &Value, value: &Value) -> bool {
        let rules = schema.as_object().expect("a schema is an object");
        rules
            .iter()
            .all(|(rule, limit)| self.follows(rules, rule, limit, value))
    }

    fn follows(
        &mut self,
        rules: &Map<String, Value>,
        rule: &str,
        limit: &Value,
        value: &Value,
    ) -> bool {
        let within = |low: bool| {
            let (limit, value) = (limit.as_f64(), value.as_f64());
            limit.zip(value).is_none_or(
                |(limit, value)| {
                    if low { value >= limit } else { value <= limit }
                },
            )
        };
        let length = value.as_array().map(Vec::len);
        let count = || usize::try_from(limit.as_u64()?).ok();
        match rule {
            "$schema" | "title" | "description" | "$defs" => true,
            "pattern" => {
                let pattern = limit.as_str().expect("a pattern is text");
                let pattern = Regex::new(pattern).expect("the pattern is valid");
                value.as_str().is_none_or(|text| pattern.is_match(text))
            }
            "maxLength" => value
                .as_str()
                .is_none_or(|text| Some(text.chars().count()) <= count()),
            "$ref" => {
                let name = limit.as_str().expect("a reference is text");
                let place = name.strip_prefix('#').expect("a reference is local");
                let target = self.root.pointer(place).expect("the target exists").clone();
                self.fits(&target, value)
            }
            "type" => match limit.as_str() {
                Some("object") => value.is_object(),
                Some("array") => value.is_array(),
                Some("string") => value.is_string(),
                Some("number") => value.is_number(),
                Some("integer") => value.is_u64(),
                other => panic!("the test knows no type {other:?}"),
            },
            "const" => value == limit,
            "enum" => limit.as_array().is_some_and(|names| names.contains(value)),
            "oneOf" => {
                let choices = limit.as_array().expect("the choices are a list");
                let fitting = choices.iter().filter(|choice| self.fits(choice, value));
                fitting.count() == 1
            }
            "minimum" => within(true),
            "maximum" => within(false),
            "minItems" => length.is_none_or(|length| Some(length) >= count()),
            "maxItems" => length.is_none_or(|length| Some(length) <= count()),
            "items" => value
                .as_array()
                .is_none_or(|items| items.iter().all(|item| self.fits(limit, item))),
            "required" => {
                let names = limit.as_array().expect("the names are a list");
                let names = names.iter().filter_map(Value::as_str);
                value
                    .as_object()
                    .is_none_or(|fields| names.into_iter().all(|name| fields.contains_key(name)))
            }
            "properties" => {
                let fields = limit.as_object().expect("the properties are an object");
                fields.iter().all(|(name, schema)| {
                    value.get(name).is_none_or(|value| {
                        self.used.insert(name.clone());
                        self.fits(schema, value)
                    })
                })
            }
            "additionalProperties" => {
                let known = rules.get("properties").and_then(Value::as_object);
                value.as_object().is_none_or(|fields| {
                    fields
                        .iter()
                        .filter(|&(name, _)| known.is_none_or(|known| !known.contains_key(name)))
                        .all(|(_, value)| *limit != Value::Bool(false) && self.fits(limit, value))
                })
            }
            other => panic!("the test knows no rule {other}"),
        }
    }
}

fn all_projects() -> [Project; 7] {
    [
        coloured_project(),
        polygon_project(),
        plain_project(),
        ring_project(),
        upright_project(),
        several_upright_project(),
        kept_upright_project(),
    ]
}

fn value(text: &str) -> Value {
    serde_json::from_str(text).expect("the text part is JSON")
}

fn add_names(schema: &Value, names: &mut BTreeSet<String>) {
    match schema {
        Value::Object(rules) => {
            for (rule, limit) in rules {
                if rule == "properties" {
                    let fields = limit.as_object().expect("the properties are an object");
                    names.extend(fields.keys().cloned());
                }
                add_names(limit, names);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| add_names(item, names)),
        _ => {}
    }
}

#[test]
fn the_written_projects_use_every_field_of_the_schema() {
    let mut schema = Schema::new();
    for project in all_projects() {
        assert!(schema.accepts(&value(&text_of(&written(&project)))));
    }
    let mut names = BTreeSet::new();
    add_names(&schema.root, &mut names);
    assert_eq!(schema.used, names);
}

#[test]
fn the_schema_refuses_a_missing_and_an_unknown_field_everywhere() {
    fn objects(value: &Value, path: &str, paths: &mut Vec<String>) {
        match value {
            Value::Object(fields) => {
                paths.push(path.to_owned());
                for (name, value) in fields {
                    objects(value, &format!("{path}/{name}"), paths);
                }
            }
            Value::Array(items) => {
                for (index, value) in items.iter().enumerate() {
                    objects(value, &format!("{path}/{index}"), paths);
                }
            }
            _ => {}
        }
    }
    for project in all_projects() {
        let whole = value(&text_of(&written(&project)));
        let mut paths = Vec::new();
        objects(&whole, "", &mut paths);
        assert!(paths.len() > 8);
        for path in paths {
            let mut changed = whole.clone();
            let object = changed.pointer_mut(&path).and_then(Value::as_object_mut);
            let object = object.expect("the object exists");
            object.insert("other".to_owned(), Value::Bool(true));
            assert!(!Schema::new().accepts(&changed), "{path}");
            for name in object_names(&whole, &path) {
                let mut changed = whole.clone();
                let object = changed.pointer_mut(&path).and_then(Value::as_object_mut);
                object.expect("the object exists").remove(&name);
                let is_free = ["/symmetry/shape", "/view/ring"].contains(&&*path)
                    || ["picture", "kept"].contains(&&*name);
                assert_eq!(Schema::new().accepts(&changed), is_free, "{path}/{name}");
            }
        }
    }
}

fn object_names(value: &Value, path: &str) -> Vec<String> {
    let object = value.pointer(path).and_then(Value::as_object);
    object.expect("the object exists").keys().cloned().collect()
}

fn changed(project: &Project, path: &str, change: Value) -> Value {
    let mut whole = value(&text_of(&written(project)));
    *whole.pointer_mut(path).expect("the value exists") = change;
    whole
}

fn reader_accepts(project: &Project, whole: &Value) -> bool {
    let mut entries = entries(project);
    entries[0] = Entry::new(TEXT, whole.to_string().as_bytes());
    opened(&archive(&entries)).is_ok()
}

fn assert_verdict(project: &Project, path: &str, change: &Value, accepted: bool) {
    let whole = changed(project, path, change.clone());
    let shown: String = change.to_string().chars().take(60).collect();
    assert_eq!(Schema::new().accepts(&whole), accepted, "{path} {shown}");
    assert_eq!(reader_accepts(project, &whole), accepted, "{path} {shown}");
}

fn limits(schema: &Value, path: &str, found: &mut BTreeSet<String>) {
    match schema {
        Value::Object(rules) => {
            for (rule, limit) in rules {
                let path = format!("{path}/{rule}");
                if limit.is_number() && rule != "const" {
                    found.insert(path);
                } else {
                    limits(limit, &path, found);
                }
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                limits(item, &format!("{path}/{index}"), found);
            }
        }
        _ => {}
    }
}

#[test]
fn the_limits_of_the_schema_are_those_of_the_reader() {
    let schema = Schema::new().root;
    let mut untested = BTreeSet::new();
    limits(&schema, "", &mut untested);
    let mut limit = |path: String| {
        let limit = schema.pointer(&path).expect("the limit exists").clone();
        untested.remove(&path);
        limit
    };
    let polygons = polygon_project();
    let placement = "/properties/slots/items/properties/placement/properties";
    for (path, rules) in [
        (
            "/slots/0/placement/offset/0",
            format!("{placement}/offset/items"),
        ),
        ("/slots/0/placement/scale", format!("{placement}/scale")),
        ("/view/zoom", "/$defs/zoom".to_owned()),
    ] {
        let least = limit(format!("{rules}/minimum")).as_f64();
        let most = limit(format!("{rules}/maximum")).as_f64();
        let (least, most) = least.zip(most).expect("the limits are numbers");
        for (number, accepted) in [
            (least, true),
            (least.next_down(), false),
            (most, true),
            (most.next_up(), false),
        ] {
            assert_verdict(&polygons, path, &json!(number), accepted);
        }
    }
    let least = limit("/$defs/whole/minimum".to_owned());
    let most = limit("/$defs/whole/maximum".to_owned());
    let more = most.as_u64().expect("the limit is whole") + 1;
    let coloured = coloured_project();
    for path in [
        "/page/longer",
        "/page/samples",
        "/page/typed/width",
        "/page/shape/height",
        "/tiles/colouring/table/0",
    ] {
        for (number, accepted) in [
            (least.clone(), true),
            (json!(-1), false),
            (most.clone(), true),
            (json!(more), false),
        ] {
            assert_verdict(&coloured, path, &number, accepted);
        }
    }
    let repeats = "/$defs/ring_view/properties/ring/properties/repeats";
    let least_repeats = limit(format!("{repeats}/minimum"));
    let most_repeats = limit(format!("{repeats}/maximum"));
    let ring = ring_project();
    for (path, number, accepted) in [
        ("repeats", least_repeats, true),
        ("repeats", json!(0), false),
        ("repeats", most_repeats, true),
        ("repeats", json!(256), false),
        ("side", least, true),
        ("side", json!(-1), false),
        ("side", most, true),
        ("side", json!(more), false),
    ] {
        assert_verdict(&ring, &format!("/view/ring/{path}"), &number, accepted);
    }
    let mut count = |path: String| {
        let count = limit(path).as_u64().expect("the limit is whole");
        usize::try_from(count).expect("the limit is small")
    };
    for (path, rules) in [
        ("/slots/0/placement/offset", format!("{placement}/offset")),
        ("/view/centre", "/$defs/centre".to_owned()),
    ] {
        let least = count(format!("{rules}/minItems"));
        assert_eq!(least, count(format!("{rules}/maxItems")));
        for (length, accepted) in [(least - 1, false), (least, true), (least + 1, false)] {
            assert_verdict(&polygons, path, &json!(vec![1; length]), accepted);
        }
    }
    let most = count("/properties/slots/maxItems".to_owned());
    let slot = value(&text_of(&written(&coloured)))["slots"][0].clone();
    for (length, accepted) in [(most, true), (most + 1, false)] {
        let slots = json!(vec![slot.clone(); length]);
        assert_verdict(&coloured, "/slots", &slots, accepted);
    }
    let signature = "/properties/symmetry/properties/signature/maxLength";
    let most = count(signature.to_owned());
    for (length, accepted) in [(most, true), (most + 1, false)] {
        let signature = json!(format!("*63({}2)", "0".repeat(length - 6)));
        assert_verdict(&polygons, "/symmetry/signature", &signature, accepted);
    }
    assert_eq!(untested, BTreeSet::new());
}

#[test]
fn the_schema_and_the_reader_agree_on_single_values() {
    let (coloured, polygons) = (coloured_project(), polygon_project());
    let plain = plain_project();
    let colouring = "/tiles/colouring/id";
    let arrangement = "/tiles/arrangement/id";
    for (project, path, texts, accepted) in [
        (
            &coloured,
            colouring,
            vec!["3a", "9z", "10a", "64a", "3zzzz"],
            true,
        ),
        (
            &coloured,
            colouring,
            vec![
                "2a", "1a", "0a", "03a", "65a", "3", "a", "3A", "3aaaaa", "3a ",
            ],
            false,
        ),
        (
            &polygons,
            arrangement,
            vec!["1a", "2a", "9z", "79a", "84a"],
            true,
        ),
        (
            &polygons,
            arrangement,
            vec!["0a", "01a", "85a", "100a", "12C", ""],
            false,
        ),
        (&plain, "/tiles/kept/id", vec!["1a", "84a"], true),
        (&plain, "/tiles/kept/id", vec!["0a", "85a", "12C"], false),
        (
            &plain,
            "/tiles/arrangement",
            vec!["default", "upright", "other"],
            false,
        ),
        (
            &polygons,
            "/tiles/arrangement",
            vec!["default", "upright"],
            true,
        ),
        (&polygons, "/tiles/arrangement", vec!["other", ""], false),
        (&polygons, "/tiles/polygons", vec!["100", "111"], true),
        (
            &polygons,
            "/tiles/polygons",
            vec!["01", "0100", "012", ""],
            false,
        ),
        (&polygons, "/slots/2/colour", vec!["#abc", "#ABCDEF"], true),
        (
            &polygons,
            "/slots/2/colour",
            vec!["#abcd", "abc", "#ggg", "white", "#12345678"],
            false,
        ),
        (
            &polygons,
            "/slots/0/picture/file",
            vec![
                "/etc/passwd",
                "pictures/13.png",
                "pictures/01.png",
                "pictures/1.gif",
            ],
            false,
        ),
        (&polygons, "/look/shading", vec!["Phong", ""], false),
        (&polygons, "/view/model", vec!["ball", "ring"], false),
        (&polygons, "/page/shape", vec!["round"], false),
        (&polygons, "/format", vec!["other"], false),
    ] {
        for text in texts {
            assert_verdict(project, path, &json!(text), accepted);
        }
    }
}

#[test]
fn the_schema_and_the_reader_refuse_values_of_other_types() {
    let polygons = polygon_project();
    for path in [
        "",
        "/version",
        "/symmetry",
        "/symmetry/signature",
        "/symmetry/shape",
        "/tiles",
        "/tiles/polygons",
        "/tiles/arrangement",
        "/tiles/arrangement/id",
        "/tiles/arrangement/table",
        "/tiles/arrangement/table/0",
        "/slots",
        "/slots/0",
        "/slots/0/colour",
        "/slots/0/picture",
        "/slots/0/picture/file",
        "/slots/0/picture/name",
        "/slots/0/placement",
        "/slots/0/placement/angle",
        "/look",
        "/look/border",
        "/look/border_colour",
        "/view",
        "/view/turn",
        "/view/centre/0",
        "/page",
        "/page/shape",
        "/page/longer",
        "/page/typed",
        "/page/samples",
    ] {
        for wrong in [json!(null), json!(true), json!([[]]), json!({"a": 1})] {
            let is_shape = path == "/symmetry/shape" && wrong.is_object();
            let whole = changed(&polygons, path, wrong.clone());
            assert_eq!(Schema::new().accepts(&whole), is_shape, "{path} {wrong}");
            assert!(!reader_accepts(&polygons, &whole), "{path} {wrong}");
        }
    }
    let plain = plain_project();
    for wrong in [json!(null), json!("12c"), json!([]), json!({"id": "12c"})] {
        assert_verdict(&plain, "/tiles/kept", &wrong, false);
    }
    let kept = value(&text_of(&written(&plain)))["tiles"]["kept"].clone();
    for (project, name) in [
        (coloured_project(), "colouring"),
        (polygons.clone(), "polygons"),
    ] {
        let mut whole = value(&text_of(&written(&project)));
        whole["tiles"]["kept"] = kept.clone();
        assert!(!Schema::new().accepts(&whole), "{name}");
        assert!(!reader_accepts(&project, &whole), "{name}");
    }
    for path in ["/version", "/page/longer", "/page/samples"] {
        assert_verdict(&polygons, path, &json!(2.0), false);
    }
    let ring = ring_project();
    for path in ["/view/ring", "/view/ring/side", "/view/ring/repeats"] {
        for wrong in [json!(null), json!(true), json!([]), json!({"a": 1})] {
            assert_verdict(&ring, path, &wrong, false);
        }
    }
    let upright = upright_project();
    for (project, accepted) in [
        (&polygons, true),
        (&plain_project(), true),
        (&coloured_project(), true),
        (&ring, false),
        (&upright, false),
        (&several_upright_project(), false),
        (&kept_upright_project(), false),
    ] {
        assert_verdict(project, "/version", &json!(1), accepted);
    }
}

#[test]
fn the_schema_and_the_reader_refuse_a_wrong_upright_arrangement() {
    for (project, path) in [
        (several_upright_project(), "/tiles/arrangement"),
        (kept_upright_project(), "/tiles/kept"),
    ] {
        let whole = value(&text_of(&written(&project)));
        let found = whole.pointer(path).expect("the value exists")["upright"].clone();
        assert_verdict(&project, path, &found, true);
        assert_verdict(
            &project,
            &format!("{path}/upright/id"),
            &json!("85a"),
            false,
        );
        for wrong in [
            json!({ "upright": true }),
            json!({ "upright": null }),
            json!({ "upright": "upright" }),
            json!({ "upright": { "id": "12c" } }),
            json!({ "upright": { "upright": found } }),
            json!({ "upright": found, "id": found["id"], "table": found["table"] }),
            json!({ "upright": found, "id": found["id"] }),
            json!({ "upright": found, "table": found["table"] }),
        ] {
            assert_verdict(&project, path, &wrong, false);
        }
    }
}

proptest! {
    #[test]
    fn every_written_project_follows_the_schema(project in projects()) {
        let text = text_of(&written(&project));
        prop_assert!(Schema::new().accepts(&value(&text)), "{text}");
    }
}
