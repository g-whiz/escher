use escher_scene::RegularTiling;
use escher_signature::Geometry;

pub(crate) const GROUPS: [Group; 3] = [
    Group {
        name: "Plane",
        geometry: Geometry::Euclidean,
        tilings: &[("*442", "{4,4}"), ("*632", "{6,3}"), ("*632", "{3,6}")],
        signatures: &[
            "*632", "*442", "*333", "*2222", "632", "442", "333", "2222", "4*2", "3*3", "2*22",
            "22*", "22x", "**", "*x", "xx", "o",
        ],
    },
    Group {
        name: "Sphere",
        geometry: Geometry::Spherical,
        tilings: &[
            ("*332", "{3,3}"),
            ("*432", "{4,3}"),
            ("*432", "{3,4}"),
            ("*532", "{5,3}"),
            ("*532", "{3,5}"),
        ],
        signatures: &[
            "*332", "*432", "*532", "332", "432", "532", "3*2", "*522", "522", "2*5", "*55", "55",
            "5*", "5x",
        ],
    },
    Group {
        name: "Hyperbolic",
        geometry: Geometry::Hyperbolic,
        tilings: &[
            ("*732", "{7,3}"),
            ("*832", "{8,3}"),
            ("*542", "{5,4}"),
            ("*642", "{6,4}"),
            ("*642", "{4,6}"),
            ("*732", "{3,7}"),
        ],
        signatures: &[
            "*732", "*642", "*542", "*433", "*443", "732", "642", "433", "*2223", "*3333", "3333",
            "*22222",
        ],
    },
];

#[derive(Debug)]
pub(crate) struct Group {
    pub(crate) name: &'static str,
    pub(crate) geometry: Geometry,
    tilings: &'static [(&'static str, &'static str)],
    signatures: &'static [&'static str],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) signature: &'static str,
    pub(crate) polygons: Option<&'static str>,
}

impl Group {
    pub(crate) fn tilings(&self) -> impl Iterator<Item = Entry> {
        self.tilings.iter().map(|&(signature, polygons)| Entry {
            signature,
            polygons: Some(polygons),
        })
    }

    pub(crate) fn signatures(&self) -> impl Iterator<Item = Entry> {
        self.signatures.iter().map(|&signature| Entry {
            signature,
            polygons: None,
        })
    }
}

impl Entry {
    pub(crate) fn name(self) -> &'static str {
        self.polygons.unwrap_or(self.signature)
    }

    pub(crate) fn tiling(self, tilings: &[RegularTiling]) -> Option<&RegularTiling> {
        let polygons = self.polygons?;
        tilings.iter().find(|tiling| tiling.to_string() == polygons)
    }
}

pub(crate) fn entries() -> impl Iterator<Item = Entry> {
    GROUPS
        .iter()
        .flat_map(|group| group.tilings().chain(group.signatures()))
}
