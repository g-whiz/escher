# Group Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-26 |
| Applies to | `crates/escher-group` |

## 1. Scope

This document specifies the crate `escher-group`. The crate builds the Conway presentation of a signature, turns a presentation and a subgroup into a coset table by coset enumeration, and finds, numbers, and evaluates the colourings of a tiling with a low-index search. Neither procedure has a computable bound on its work, so both run within limits and claim nothing beyond what they completed.

These topics are owned elsewhere or left out:

- The side presentation of a fundamental domain is a function of `escher-domain`, which builds a `Presentation` of this crate (Section 5.4 of `docs/design/domain.md`).
- The lines and options of the command line that print presentations and colourings are specified in `docs/design/cli.md`, and the fill of a tile by its colour in `docs/design/render.md`.
- Reidemeister-Schreier rewriting, names of subgroups, and a marker for normal subgroups are not part of this crate.
- The search takes no subgroup argument, and the relator-based (HLT) strategy is not implemented (`DEC-33`, `DEC-41`).

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.1. Terminology

This document uses the terms of Section 2.2 of the colouring reference and of the notation reference, the term order of Section 2.1 of the signature design, and the terms colouring and side of Section 2.1 of the architecture. It cites documents by these short names:

| Document | Short name |
| --- | --- |
| `docs/research/colourings.md` | the colouring reference |
| `docs/research/orbifold-notation.md` | the notation reference |
| `docs/research/symmhub.md` | the SymmHub reference |
| `docs/design/architecture.md` | the architecture |
| `docs/design/poc-plan.md` | the plan |
| `docs/design/signature.md` | the signature design |
| `docs/rust-coding-standards.md` | the coding standard |

It adds these terms:

- generator: One of the named free generators of a presentation, numbered from 0.
- letter: A generator or the inverse of a generator.
- column: The position of a letter in a row of a coset table, $2k$ for generator $k$ and $2k + 1$ for its inverse.
- word: A finite sequence of letters, read from left to right. The empty word is the identity.
- freely reduced: Having no letter directly followed by its inverse.
- cyclically reduced: Freely reduced, and with a last letter that is not the inverse of the first.
- relator: A word that equals the identity in the group, stored as a base word and an exponent.
- expanded relator: The base of a relator written out exponent times.
- presentation: A list of generator names and a list of relators.
- Conway presentation: The presentation that Section 9.1 of the notation reference reads from a signature.
- Greek generator: The generator of [CH] that circumnavigates one feature of a signature. In a Conway presentation it is `a<i>`, `g<i>`, `l<i>`, or `w<i>` (Section 5.1).
- side presentation: The presentation of a fundamental domain with one generator for each side, which `escher-domain` builds.
- cyclic conjugate: A rotation of a word.
- coset: A right coset $Hg$ of the subgroup $H$, named in a coset table by a number from 0.
- coset table: A table with one row for each coset and one column for each letter, whose entry in row $c$ and column $x$ is the coset $c^x$ (Section 7.9 of the colouring reference).
- live coset: A coset number that no coincidence has eliminated. An eliminated number is dead.
- index: The number of rows of a complete coset table, which is the index of the subgroup.
- definition, deduction, coincidence: The three events of Section 7.10 of the colouring reference.
- scan: The trace of a word from a coset forwards and backwards, with the outcomes of Section 7.10 of the colouring reference.
- deduction stack: The list of entries written and not yet scanned.
- lookahead: A scan of every relator at every live coset without a definition (Section 7.11 of the colouring reference).
- closing pass: The scan of every relator at every live coset and of every subgroup generator at coset 0 that ends every enumeration (Section 7.7).
- one-letter relator: A relator whose expanded relator, cyclically reduced, is a single letter.
- coset limit: The largest number of cosets that one enumeration may define.
- standard: Numbered in the lenlex standard of [GAP], in which the first occurrence of each coset number, read row by row over all columns, precedes that of every larger number (Section 7.14 of the colouring reference).
- low-index search: The search through a tree of partial coset tables for the subgroups whose index is at most a bound (Section 7.17 of the colouring reference).
- partial table: A coset table in which some entries are undefined. A node of the search holds one.
- run: One depth-first traversal of the search tree with a bound $n$ on the number of rows (Section 7.11).
- candidate: One value that the search tries for the first undefined entry of a node.
- contradiction: A scan of a partial table that completes with two different cosets.
- class: A conjugacy class of subgroups of finite index.
- class table: The least standard table of a class in the order of GRP-37, which the first-in-class test keeps.
- first-in-class test: The test that a partial table can still extend to the least table of its class (Section 7.11).
- leaf check: The scan of every relator at every coset of a complete table before the search passes it on (GRP-33).
- base coset: The coset that a relabelling numbers 0.
- colour count: The index of the subgroup of a colouring.
- valid colouring: A colouring whose subgroup contains no generator of the presentation, tested on its table as GRP-42 states.
- colouring set: The colourings that a call of the search returns, which `ColouringSet` selects (Sections 7.13 and 7.18).
- colouring id: The text `<colour count><letters>` that names one colouring (GRP-37).
- step: One read of a table entry by the search (GRP-29).
- search budget: The largest number of steps that one run, or one set of runs by index, may take.
- index limit: The largest colour count that a call lists.
- complete to: A call is complete to $m$ when it has found every colouring of every colour count from 1 to $m$.

## 3. Public Surface

### 3.1. Items

GRP-1. The crate MUST export exactly the items of this section from its root, each through one path, and MUST give no type a public field, because a public field or a second constructor lets a caller build a word, a presentation, or a table that breaks the invariants of Section 3.2 (API-10 of the coding standard).

This listing shows each public item with its signature. Bodies are omitted:

```rust
pub struct Letter { /* private */ }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord
impl Letter {
    #[must_use] pub fn generator(index: u8) -> Self;
    #[must_use] pub fn inverse_of(index: u8) -> Self;
    #[must_use] pub fn index(self) -> u8;
    #[must_use] pub fn is_inverse(self) -> bool;
    #[must_use] pub fn inverse(self) -> Self;
}

pub struct Word { /* private */ }
// derives Clone, Debug, Default, PartialEq, Eq, Hash
impl FromIterator<Letter> for Word {}
impl Word {
    #[must_use] pub fn new() -> Self;
    #[must_use] pub fn letters(&self) -> &[Letter];
    #[must_use] pub fn len(&self) -> usize;
    #[must_use] pub fn is_empty(&self) -> bool;
    #[must_use] pub fn inverse(&self) -> Self;
    #[must_use] pub fn freely_reduced(&self) -> Self;
    #[must_use] pub fn cyclically_reduced(&self) -> Self;
}

pub struct Relator { /* private */ }
// derives Clone, Debug, PartialEq, Eq, Hash
impl Relator {
    pub fn new(base: Word, exponent: u32) -> Result<Self>;
    #[must_use] pub fn base(&self) -> &Word;
    #[must_use] pub fn exponent(&self) -> u32;
    #[must_use] pub fn expanded_len(&self) -> u64;
}

pub struct Presentation { /* private */ }
// derives Clone, Debug, PartialEq, Eq, Hash
impl Presentation {
    pub fn new(names: Vec<String>, relators: Vec<Relator>) -> Result<Self>;
    #[must_use] pub fn generator_count(&self) -> usize;
    #[must_use] pub fn generator_names(&self) -> &[String];
    #[must_use] pub fn relators(&self) -> &[Relator];
    #[must_use] pub fn display_word<'a>(&'a self, word: &'a Word) -> Option<WordDisplay<'a>>;
    #[must_use] pub fn display_relator<'a>(&'a self, relator: &'a Relator) -> Option<RelatorDisplay<'a>>;
}

pub struct WordDisplay<'a> { /* private */ }
// derives Clone, Copy, Debug
impl core::fmt::Display for WordDisplay<'_> {}

pub struct RelatorDisplay<'a> { /* private */ }
// derives Clone, Copy, Debug
impl core::fmt::Display for RelatorDisplay<'_> {}

pub fn conway_presentation(signature: &escher_signature::Signature) -> Result<Presentation>;

pub struct CosetLimit { /* private */ }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash
impl CosetLimit {
    pub const DEFAULT: Self;
    pub const MAX: Self;
    pub fn new(cosets: u32) -> Result<Self>;
    #[must_use] pub fn get(self) -> u32;
}
impl Default for CosetLimit {}

pub fn enumerate(presentation: &Presentation, subgroup: &[Word], limit: CosetLimit) -> Result<CosetTable>;

pub struct CosetTable { /* private */ }
// derives Clone, Debug, PartialEq, Eq, Hash
impl CosetTable {
    #[must_use] pub fn index(&self) -> usize;
    #[must_use] pub fn generator_count(&self) -> usize;
    #[must_use] pub fn image(&self, coset: u32, letter: Letter) -> Option<u32>;
    #[must_use] pub fn trace(&self, coset: u32, word: &Word) -> Option<u32>;
    #[must_use] pub fn image_by_sides(&self, coset: u32, sides: &[u8]) -> Option<u32>;
    #[must_use] pub fn row(&self, coset: u32) -> Option<&[u32]>;
    #[must_use] pub fn permutation(&self, letter: Letter) -> Option<Vec<u32>>;
}

pub struct IndexLimit { /* private */ }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash
impl IndexLimit {
    pub const DEFAULT: Self;
    pub const MAX: Self;
    pub fn new(index: u32) -> Result<Self>;
    #[must_use] pub fn get(self) -> u32;
}
impl Default for IndexLimit {}

pub struct SearchBudget { /* private */ }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash
impl SearchBudget {
    pub const DEFAULT: Self;
    pub const MAX: Self;
    pub fn new(steps: u64) -> Result<Self>;
    #[must_use] pub fn get(self) -> u64;
}
impl Default for SearchBudget {}

pub enum ColouringSet {
    All,
    Valid,
    ValidClasses,
}
// derives Clone, Copy, Debug, PartialEq, Eq, Hash

pub fn count_colourings(presentation: &Presentation, set: ColouringSet, limit: IndexLimit, budget: SearchBudget) -> Result<ColouringCounts>;
pub fn colourings(presentation: &Presentation, set: ColouringSet, limit: IndexLimit, budget: SearchBudget) -> Result<Colourings>;
pub fn colourings_of_index(presentation: &Presentation, set: ColouringSet, colours: IndexLimit, budget: SearchBudget) -> Result<ColouringsOfIndex>;
pub fn free_classes_of_index(presentation: &Presentation, stabilizer: &[Word], index: u32, budget: SearchBudget) -> Result<ColouringsOfIndex>;

pub struct ColouringCounts { /* private */ }
// derives Clone, Debug, PartialEq, Eq
impl ColouringCounts {
    #[must_use] pub fn requested(&self) -> u32;
    #[must_use] pub fn complete_to(&self) -> u32;
    #[must_use] pub fn colourings(&self, colours: u32) -> Option<u64>;
    #[must_use] pub fn classes(&self, colours: u32) -> Option<u64>;
}

pub struct Colourings { /* private */ }
// derives Clone, Debug, PartialEq, Eq
impl Colourings {
    #[must_use] pub fn requested(&self) -> u32;
    #[must_use] pub fn complete_to(&self) -> u32;
    #[must_use] pub fn list(&self) -> &[Colouring];
    #[must_use] pub fn count(&self, colours: u32) -> Option<u64>;
    #[must_use] pub fn find(&self, id: ColouringId) -> Option<&Colouring>;
}

pub struct ColouringsOfIndex { /* private */ }
// derives Clone, Debug, PartialEq, Eq
impl ColouringsOfIndex {
    #[must_use] pub fn colours(&self) -> u32;
    #[must_use] pub fn is_complete(&self) -> bool;
    #[must_use] pub fn list(&self) -> &[Colouring];
    #[must_use] pub fn find(&self, id: ColouringId) -> Option<&Colouring>;
}

pub struct Colouring { /* private */ }
// derives Clone, Debug, PartialEq, Eq, Hash
impl Colouring {
    #[must_use] pub fn id(&self) -> ColouringId;
    #[must_use] pub fn class(&self) -> ColouringId;
    #[must_use] pub fn colours(&self) -> u32;
    #[must_use] pub fn table(&self) -> &CosetTable;
    #[must_use] pub fn colour_of(&self, sides: &[u8]) -> Option<u32>;
    #[must_use] pub fn contained_generator(&self) -> Option<u8>;
}

pub struct ColouringId { /* private */ }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord
impl ColouringId {
    pub const MAX_ARRANGEMENT_INDEX: u32;
    #[must_use] pub fn colours(self) -> u32;
    #[must_use] pub fn ordinal(self) -> u32;
    pub fn parse_arrangement(text: &str) -> Result<Self>;
}
impl core::fmt::Display for ColouringId {}
impl core::str::FromStr for ColouringId { type Err = Error; }

pub struct Error { /* private */ }
// derives Clone, Debug, PartialEq, Eq, and std::error::Error and Display through thiserror
impl Error {
    #[must_use] pub fn kind(&self) -> ErrorKind;
}

#[non_exhaustive]
pub enum ErrorKind {
    InvalidPresentation,
    InvalidWord,
    LimitExceeded,
    CosetLimitReached,
    UnsupportedSignature,
    InvalidColouringId,
}
// derives Clone, Copy, Debug, PartialEq, Eq, Hash

pub type Result<T> = core::result::Result<T, Error>;
```

### 3.2. Meaning and Invariants

Each item guarantees its invariant by construction, so no caller checks it. This table holds what the listing and the later sections do not say:

| Item | Invariant |
| --- | --- |
| `Letter` | Stores the column as a private `u16`, at most 511. `Ord` orders letters by column, so generator $k$ precedes its inverse, which precedes generator $k + 1$ |
| `Word` | Any sequence, including the empty word. A word carries no names and may use a generator that a given presentation lacks |
| `Relator` | The base is not empty, has at most 4096 letters, and is kept as given. The exponent is at least 1 |
| `Presentation` | Every check of Section 4.3 passed. The relators are those given, in the order given |
| `display_word`, `display_relator` | `None` when the word or relator uses a generator that the presentation lacks |
| `CosetTable` | Complete, compressed, and standard (Section 6.2). The number of cosets is stored, so a table with no columns has index 1 |
| `image`, `trace`, `row`, `permutation` | `None` when the coset is not below the index or a letter uses a generator that the table lacks |
| `permutation` | Element $c$ is $c^x$ |
| `CosetLimit`, `IndexLimit`, `SearchBudget` | $1 \leq$ value $\leq$ `MAX`. Section 6.3 gives the values of `CosetLimit`, and Section 7.12 those of the other two |
| `ColouringSet` | `Valid` returns exactly the colourings of `All` whose `contained_generator()` is `None`, and `ValidClasses` exactly the colourings of `Valid` whose `class()` equals their `id()`, each in the same order, with ids numbered again from `a` (GRP-37, GRP-43, GRP-44) |
| `Colourings::list` | Ordered by colour count, then by id |
| `requested`, `complete_to` | The index limit of the call, and how far it is complete. $0 \leq$ `complete_to()` $\leq$ `requested()` |
| `ColouringCounts::colourings`, `classes`, and `Colourings::count` | `None` for 0 and above `complete_to()`. `Some(0)` for a colour count without a colouring |
| `ColouringsOfIndex` | Ordered by id. When `is_complete()` is false, the run stopped at a limit, the list is empty, and the result claims nothing |
| `find` | `None` when the list holds no colouring with that id. That shows that the id does not exist only when the result is complete for the colour count of the id |
| `Colouring` | Its table is complete, compressed, and standard. Coset 0 is the subgroup |
| `Colouring::class` | The id of the colouring of its class that the relabelling from the least base coset kept (GRP-43). With `ValidClasses` and from `free_classes_of_index`, equal to `id()` |
| `colour_of` | The rule of GRP-38. `None` when a side has no generator in the table |
| `image_by_sides` | The rule of GRP-38 from a given start coset. `None` when the coset is not below the index or a side has no generator in the table |
| `contained_generator` | The least generator that lies in the subgroup, and `None` exactly for a valid colouring (GRP-42) |
| `ColouringId` | Colour count from 1 to 84, from 1 to 64 when `FromStr` read it, and ordinal from 1 to 475254. `Ord` orders by colour count, then by ordinal |

Every public type is `Send`, `Sync`, and `'static`, except `WordDisplay` and `RelatorDisplay`, which borrow and are `Send` and `Sync`.

### 3.3. Source Layout

The crate has these private modules, each a file named after the module:

- `src/lib.rs`: The crate-level documentation, the re-exports, and, for the unit tests only, the module `common` of the integration tests, loaded through a `#[path]` attribute.
- `src/error.rs`: `Error`, `ErrorKind`, `Result`, and the private detail enum.
- `src/word.rs`: `Letter` and `Word`.
- `src/presentation.rs`: `Relator`, `Presentation`, the name checks, and the display adapters.
- `src/conway.rs`: `conway_presentation`.
- `src/table.rs`: `CosetTable`, `CosetLimit`, and the relabelling of Section 6.2.
- `src/enumerate.rs`: `enumerate`, the steps of Sections 7.1 to 7.9, the preparation of the relators that the search shares, and the crate-private run statistics.
- `src/search.rs`: `IndexLimit`, `SearchBudget`, `ColouringSet`, the four search functions, and the crate-private search settings and statistics.
- `src/colouring.rs`: The result types, `ColouringId`, `colour_of`, and the validity test of Section 7.18.

A helper that only the integration tests use belongs outside `common`, because the unit tests compile `common` too, and a helper that they do not use fails the build.

## 4. Words, Relators, and Presentations

### 4.1. Letters and Words

GRP-2. Every operation on `Letter` and `Word` MUST return without a panic for every input and MUST use no recursion, because words come from untrusted callers and can be long, and a panic or a deep recursion stops the caller (ERR-5 of the coding standard).

The generator index of a letter is a `u8`, so a letter names at most 256 generators, which equals the generator limit of Section 15. This makes the constructors infallible.

`freely_reduced` pushes each letter on a stack and pops the top instead when the letter is the inverse of the top. `cyclically_reduced` reduces freely and then strips the first and last letters while they are inverse to each other.

### 4.2. Relators

GRP-4. `Relator::new` MUST return `InvalidPresentation` for an empty base or an exponent of 0, and `LimitExceeded` for a base of more than 4096 letters, because an empty relator has no text and an expanded length of 0, and an unbounded base makes every later step unbounded. The checks run in this order, and the first failure is returned.

A relator stores its base and exponent and never expands them. An order is up to `u32::MAX` (SIG-18 of the signature design), so the relator `g1^4000000000` can be built and printed, and only `enumerate` and the search refuse it, through the limit on expanded letters of Section 15.

`Relator::new` does not reduce its base. The relator $(x x^{-1})^3$ is accepted, and `enumerate` drops it as empty after cyclic reduction (step 1 of Section 7.3).

### 4.3. Presentations

GRP-5. `Presentation::new` MUST check the generator names, the number of generators and relators, and that every letter of every relator names a generator of the presentation, and MUST NOT reduce or reorder a relator, because a caller reads the relators back as it gave them.

A generator name is 1 to 32 bytes, matches `[A-Za-z][A-Za-z0-9]*`, and differs from every other name of the presentation, so a caller can print it without escaping. A presentation has at most 256 generators and at most 1024 relators (Section 15). A presentation with no generator and no relator is valid, and it presents the trivial group.

The checks run in this order, and the first failure is returned: the number of generators, each name in order, the number of relators, and each relator in order.

### 4.4. Text Form

GRP-3. `WordDisplay` and `RelatorDisplay` MUST write the text of this section, because `escher-cli` prints it unchanged (CLI-38 of `docs/design/cli.md`).

A word is written as its letters separated by one space. A generator is written as its name, and an inverse as the name followed by `^-1`. The empty word is written `1`. Runs of a letter are not compressed, so the crosscap relator is `z1 z1 w1^-1`.

A relator is written by these rules, applied in order:

1. An exponent of 1 is written as the base alone, such as `x1^-1 y1^-1 x1 y1 a1^-1`, `l1`, or `g1^-1`.
2. A base of one generator with an exponent above 1 is written as the name, `^`, and the exponent, such as `g1^5`.
3. Any other base with an exponent above 1, including a base of one inverse letter, is written in parentheses, followed by `^` and the exponent, such as `(r1 r2)^5` or `(g1^-1)^3`.

## 5. Conway Presentation

### 5.1. Steps and Names

GRP-6. `conway_presentation` MUST build the presentation of steps 1 to 5 of Section 9.1 of the notation reference ([CH] pp. 255-257), with the features in the order of the accessors of `Signature` and the generator names and relator order of this section, because `escher info` prints the text, and an order or a name that differs between runs changes every snapshot.

The features are taken in the order handles, cone points, boundaries, and crosscaps, which is also the order of the global relation in [CBG] (Section 9.1 of the notation reference). [CH] fixes the base point and the left-to-right order in its Figure 21.

Each kind of generator is numbered from 1 across the whole signature. The reflections are numbered across all boundaries. These names are a proposal (`DEC-34`):

| Feature | Generators of [CH] | Names, in this order | Relators, in this order |
| --- | --- | --- | --- |
| Handle $i$ | $X$, $Y$, $\alpha$ | `x<i>`, `y<i>`, `a<i>` | `x<i>^-1 y<i>^-1 x<i> y<i> a<i>^-1` |
| Cone point $i$ of order $A$ | $\gamma$ | `g<i>` | `g<i>^A` |
| Boundary $i$ with $n \geq 1$ corners of orders $a, \ldots, c$ | $P, \ldots, S$, $\lambda$ | `r<k>` to `r<k+n>`, then `l<i>` | `P^2`, `(P Q)^a`, `Q^2`, ..., `(R S)^c`, `S^2`, then `l<i>^-1 P l<i> S^-1` |
| Crosscap $i$ | $Z$, $\omega$ | `z<i>`, `w<i>` | `z<i> z<i> w<i>^-1` |
| Global | | | The product of every Greek generator in feature order, last |

A relation $u = v$ of [CH] becomes the relator $u v^{-1}$ (Section 14.1). The direction of the commutator and of the boundary conjugation is that of [CH] (Section 9.1 of the notation reference).

A corner relator has the base of two letters and the corner order as its exponent, and a cone relator the base of one letter and the cone order as its exponent. The global relator has exponent 1 and is omitted when the signature has no Greek generator, which is only the trivial signature `1`.

### 5.2. Boundary Without Corners

GRP-7. A boundary without corners MUST give one reflection `r<k>`, with the relators `r<k>^2` and `l<i>^-1 r<k> l<i> r<k>^-1`, because this is the reading of the three presentations of `22*`, `**`, and `*x` that [CBG] prints (pp. 129-131, Section 9.1 of the notation reference), and no source states step 3 for $n = 0$ in general (`UNV-22`).

The relator `r<k>^2` follows [CBG], which writes $P^2 = 1$ for `22*` and `*x`. [SINGERMAN] and [MACBEATH] print no relation $c_{i0}^2 = 1$ for an empty period cycle (Section 9.2 of the notation reference).

### 5.3. Trivial and Non-Compact Signatures

GRP-8. `conway_presentation` MUST return `UnsupportedSignature` for a signature with an infinite order, because no section of the notation reference records the presentation of a cone point or corner of infinite order, and a presentation without a source would give colourings that no test can check.

The trivial signature `1` gives a presentation with no generator and no relator. Its coset table over the trivial subgroup has index 1 and no column.

## 6. Coset Tables

### 6.1. Conventions

GRP-9. A coset table MUST use right cosets and the right action, number the cosets from 0 with coset 0 the subgroup, order its columns generator $k$ then its inverse for $k$ from 0, and store its number of cosets, because every enumeration source uses right cosets and a right action (Section 7.21 of the colouring reference, `DEC-36`), and a table with no column has no other way to report its index.

The entry in row $c$ and column $x$ is $c^x$, the coset that $x$ takes $c$ to by multiplication from the right ([GAP] Section 47.6-1, Section 7.9 of the colouring reference). A word acts letter by letter from left to right, so `trace(c, w)` is $c^{w_1 w_2 \cdots}$. A colouring uses left cosets (Section 5.10 of the architecture), so `colour_of` converts by the rule of GRP-38, under `UNV-17`.

The table is one flat `Vec<u32>` in row-major order, beside the stored number of cosets.

### 6.2. Standard Form

GRP-15. `enumerate` MUST return a table that is complete, compressed, and standard, because a caller compares tables for equality to recognize equal subgroups, and a table numbered in the order of the run would make equal subgroups give unequal values.

Complete means that every entry of every row is defined. Compressed means that the dead rows are removed and the cosets renumbered without gaps ([BROWN2011] p. 5). Standard is the lenlex standard of [GAP] Sections 47.7 and 47.7-1, which uses all columns (Section 7.14 of the colouring reference).

One relabelling does both, as the last step of the enumeration. It gives new number 0 to coset 0 and then reads the rows in the order of their new numbers. Within a row it reads the columns in order and gives the next new number to each live coset that has none. This is the procedure of [HULPKE2010] p. 78, read over all columns instead of the generator columns only (Section 7.14 of the colouring reference).

Lemma III.26 of [HULPKE2010] gives a bijection between subgroups of index $n$ and standardized tables for the standard that ignores the inverse columns. For the standard over all columns, Proposition 5.6 of [HOLT2005] (p. 189) and [SIMS1994] (p. 252) state the bijection without a stand-alone proof (item 26 of Section 14.1 of the colouring reference). It is part of `UNV-19`, and a property test checks the consequence that this design needs.

When two calls differ only in the order of the relators or of the subgroup generators and both return a table, the two tables are equal. Whether a call finishes within a limit is not invariant, because the number of cosets that a run defines can depend on the order, the spelling, and the length of the relators and of the subgroup generators. The documentation of `enumerate` states both parts.

### 6.3. Coset Limit

GRP-16. The enumeration MUST count every coset that it defines against the limit, including coset 0 and the cosets that a coincidence later eliminates, and MUST return `CosetLimitReached` when it needs a new coset after it has defined `limit` cosets, because a count of live cosets falls after each coincidence and so bounds neither the memory nor the time of a run.

The DEFINE of [HOLT2005] counts the same way (pp. 151, 153, and 167, Section 7.16 of the colouring reference). A table of index $n$ has $n$ rows, each defined once, so a limit below $n$ always returns `CosetLimitReached`. `escher-cli` relies on this when it skips the enumeration of a group whose order is above the limit (CLI-39 of `docs/design/cli.md`).

The default is 16384 and the maximum 1048576 (`DEC-33`, `DEC-69`). The largest group order of a domain that `escher-domain` builds is 400, for `*(100)22`, and every Conway and side presentation of a spherical domain that was measured defined exactly its group order of cosets. `CosetLimit::new` returns `LimitExceeded` for 0 or a value above `MAX`.

## 7. Coset Enumeration

### 7.1. Strategy

GRP-10. `enumerate` MUST follow the steps of Section 7.3, because each step is tied to its source or to the test that carries it, and a different strategy breaks that tie.

The strategy is Felsch's (`DEC-33`), which defines the first open entry "by rows and within a row by columns", and this "guarantees that the image of each coset under each generator will be defined at some point" ([HULPKE2010] p. 77, Section 7.12 of the colouring reference). That guarantee is the hypothesis of the theorems under which an enumeration of a subgroup of finite index terminates: Theorem III.24 of [HULPKE2010], Theorem 5.3 of [HOLT2013], and Theorem 5.5 of [HOLT2005] (p. 161), whose Felsch procedure meets it (p. 166, Section 7.15 of the colouring reference). The theorems concern the books' procedures, not this crate's code.

### 7.2. Data Structures

The enumeration keeps these structures, all as flat vectors with indexes and no references between elements:

- The table: one `Vec<u32>`, with entry `row * columns + column` and `u32::MAX` as the undefined marker. A row is appended at each definition, and no row is reused before the relabelling.
- The representatives: a `Vec<u32>` with `p[c] == c` for a live coset (Section 7.13 of the colouring reference). The lookup is a loop with path compression.
- The deduction stack: a `Vec<(u32, u16)>` of a coset and a column, with a crate-private cap of 65536 entries (Section 7.6).
- The coincidence queue: a `Vec<u32>` with a read position, cleared after each coincidence and the merges that follow from it. A coset enters it only when a merge removes it, so it holds at most the cosets defined.
- The relators: each expanded, cyclically reduced relator and its inverse, stored twice in a row, so a cyclic conjugate is a pair of a relator and an offset with no test for the end.
- The conjugate lists: for each column $x$, the list $R_x$ of the distinct cyclic conjugates that start with $x$ ([HULPKE2010] Note III.22, Section 7.12 of the colouring reference).

GRP-25. The conjugate lists MUST hold each distinct cyclic conjugate once, because a relator such as $(r_1 r_2)^{1000}$ has 2000 cyclic conjugates of which only 2 are distinct, and scanning duplicates multiplies the work by the exponent without changing a table.

Duplicates are removed across the whole presentation, between two relators and between a relator and an inverse. The enumeration keys each cyclically reduced word by its least rotation, keeps a set of these keys, and skips a word whose key is already in the set. For a word that it keeps, it lists the conjugates at the offsets below the shortest period of the word, which it finds with the prefix function. The lists are built in a fixed order, by relator in input order, then the relator before its inverse, then by offset, so the run is deterministic (GRP-18).

Columns of involutions are not merged, because uniform columns keep the layout of Section 6.1.

### 7.3. Steps

`enumerate` runs these steps. The column "Code-only part" names what only this design or SymPy's code states at step level, and `UNV-19` covers it. The page numbers of the sources are those of Sections 7.9 to 7.16 of the colouring reference. Every definition, in step 3 or step 5, first checks the limit as step 5 states:

| Step | What | Source | Code-only part |
| --- | --- | --- | --- |
| 1 | Check the limits of Section 15 and the letters of each subgroup generator, in the order of Section 8.2. Expand each relator, cyclically reduce it, and drop it when empty. Mark the one-letter relators. Form the conjugate lists of Section 7.2 | [HULPKE2010] pp. 75-76, [HOLT2005] pp. 165-166 | None |
| 2 | Start with coset 0 and every entry undefined. Apply the rule of Section 7.5 to coset 0 | [HULPKE2010] p. 72, [HOLT2005] p. 152 | The rule of Section 7.5 |
| 3 | Process the deductions that step 2 pushed (step 6). Then scan and fill each subgroup generator at coset 0, in order. Trace the word forwards and backwards until each trace meets an undefined entry or the traces meet. Where more than one gap is left, define a new coset at the first undefined position of the forward trace, apply the rule of Section 7.5 to it, and process the deductions (step 6). Then replace the coset of each trace by its representative, because a coincidence may have removed it, and continue each trace from the position where it stopped. Repeat until the traces meet, which completes correctly or gives a coincidence (step 8), or until one gap is left, which is a deduction written both ways and pushed. After each subgroup generator, process the deductions (step 6) | [HAVAS1991] p. 193, the COSETENUMERATIONC and SCANANDFILL of [HOLT2005] pp. 166 and 163, [SIMS1994] pp. 181-183 | Processing the deductions after each definition, and resuming the traces, so that filling a word reads each of its letters once |
| 4 | Find the first undefined entry among the live cosets, by rows and within a row by columns. If there is none, go to step 10 | [HULPKE2010] p. 77, [HOLT2013] p. 17, [HOLT2005] p. 165 | A cursor that only moves forward. When it passes the last row, one full rescan of the live rows looks for a gap behind it |
| 5 | If `limit` cosets have been defined, return `CosetLimitReached` (GRP-16). Otherwise define a new coset $j$ with $i^x = j$ and $j^{x^{-1}} = i$, apply the rule of Section 7.5 to $j$, push $(i, x)$, and process the deductions | [HOLT2013] p. 15, the DEFINE of [HOLT2005] p. 153 | None |
| 6 | Process the deductions: while the stack is not empty, apply Section 7.6 when it holds the cap or more, and otherwise pop $(a, x)$ and scan as Section 7.4 states. Then return to the step that started the processing. After step 5 or step 10, that is step 4 | [HULPKE2010] Note III.22, [BROWN2011] p. 4, the PROCESSDEDUCTIONS of [HOLT2005] pp. 165-166, [SIMS1994] p. 234 | The order of the overflow (step 9) |
| 7 | Scan a word at a coset: trace the longest defined prefix forwards and the longest defined suffix backwards. The scan completes correctly, completes with two different cosets, which is a coincidence (step 8), leaves exactly one gap, which is a deduction written both ways and pushed, or yields nothing | [HULPKE2010] p. 75, the SCAN of [HOLT2005] pp. 153 and 155, [SIMS1994] pp. 181-183 | None |
| 8 | Process a coincidence of $\alpha$ and $\beta$: merge them, which finds their representatives and, when these differ, makes the smaller the representative of the larger and queues the larger. While the queue is not empty, remove its first coset $\gamma$. For each column $x$ with $\delta = \gamma^x$ defined, clear $\delta^{x^{-1}}$, and let $\mu$ and $\nu$ be the representatives of $\gamma$ and $\delta$. Then do the first of these that applies. If $\mu^x$ is defined, merge $\nu$ and $\mu^x$. Otherwise, if $\nu^{x^{-1}}$ is defined, merge $\mu$ and $\nu^{x^{-1}}$. Otherwise set $\mu^x = \nu$ and $\nu^{x^{-1}} = \mu$. Push $(\mu, x)$ for each entry written (GRP-12) | [HOLT2013] p. 17, [HULPKE2010] p. 76, the REP, MERGE, and COINCIDENCE of [HOLT2005] pp. 157-158, [SIMS1994] pp. 190-191 | The pushes, which [HOLT2005] states in prose only (p. 165) |
| 9 | Overflow of the stack: Section 7.6 | [BROWN2011] p. 4, the LOOKAHEAD of [HOLT2005] pp. 164 and 166 | The order of emptying and lookahead, which is the reverse of [HOLT2005] |
| 10 | Closing pass: Section 7.7. If it changes anything, go to step 4 | [HULPKE2010] p. 75, Theorem 5.2 of [HOLT2013], and Theorem 5.2 of [HOLT2005] pp. 154-155 | The pass is this design's safeguard (GRP-14) |
| 11 | Relabel once, as Section 6.2 states, and return the table | [BROWN2011] p. 5, [HULPKE2010] p. 78, [GAP] Sections 47.7 and 47.7-1, [HOLT2005] pp. 167-168 | Relabelling in one pass without swaps |

GRP-12. Every entry that a scan, a definition, a coincidence, or the rule of Section 7.5 writes MUST be pushed on the deduction stack, because an entry that is never scanned can leave a relator unchecked at a coset, and the closing pass then has to find the fault.

GRP-13. A coincidence MUST keep the smaller coset number and MUST process the further coincidences through a queue, because coset 0 is the subgroup and must survive every merge, and a recursive merge has no bound on its depth (Section 7.13 of the colouring reference).

### 7.4. Scans of a Deduction

GRP-11. When it pops $(a, x)$, the enumeration MUST scan at $a$, if $a$ is live, every conjugate of $R_x$, and at $b = a^x$, if $b$ is defined and live, every conjugate of $R_{x^{-1}}$, selected by the letter $x$ of the popped entry, reading $b$ after the scans at $a$ and scanning at $b$ only when $a$ is still live, because SymPy's variant, which scans every popped entry with the lists of its caller, never finished on the rotation doubles that a prototype tried and returned wrong tables without a closing pass.

This is the rule of [HULPKE2010] Note III.22, pp. 75-76, of [HOLT2005] p. 166, and of [SIMS1994] p. 234 (Section 7.12 of the colouring reference). The scans at $a$ stop when a scan kills $a$ by a coincidence. Skipping the scan at $b$ then rests on GRP-12, because the coincidence pushes the entries that it writes. This is a reading of this design.

### 7.5. One-Letter Relators

GRP-26. For each one-letter relator $x$, the enumeration MUST set $c^x = c$ and $c^{x^{-1}} = c$ at coset 0 and at each new coset $c$, and push both entries, because the global relator of every Conway presentation with exactly one Greek generator is such a relator, and without this rule the enumeration defines a new coset for it at each coset and finds the coincidence afterwards, which about doubles the cosets defined.

[CANNON-HAVAS1992] states the rule "each coset j must be mapped to itself by each of the defining relators" (Section 2.2, p. 3, Section 7.10 of the colouring reference), which fixes the entry of column $x$ in every row. Writing it when the row is created is this design's own, under `UNV-19`. When the cyclically reduced relator is $x^{-1}$, the same two entries result. A one-letter relator also stays in the conjugate lists, so the scans of Section 7.4 check it like any other.

### 7.6. Overflow of the Deduction Stack

GRP-27. When the deduction stack holds its cap or more at the top of step 6, the enumeration MUST first empty the stack and then run a lookahead that scans every relator at every live coset without a definition, pushing every entry that the lookahead writes, and the cap MUST be a crate-private parameter that a test can set to 1, because no known input reaches the default cap, and only a small cap exercises the overflow path.

The lookahead is that of [BROWN2011] p. 4 (Section 7.11 of the colouring reference). [HOLT2005] runs the lookahead first and then empties the stack (p. 166). The reverse order, which keeps the entries that the lookahead writes, is a choice of this design.

The cap is checked only at the top of step 6, so one coincidence or one lookahead can push the stack past the cap. Section 15 states the bound on the memory that follows. At a cap of 1, every entry that the lookahead pushes starts another emptying and another lookahead, so such a run is Felsch with the lookahead as its only scans.

### 7.7. Closing Pass

GRP-14. `enumerate` MUST return a table only after a closing pass has scanned every relator at every live coset and every subgroup generator at coset 0, without a definition, and found that each completes correctly, because the correctness of a returned table then rests on the sourced statement about closed tables and not on any step that only code states.

That statement is in [HULPKE2010] p. 75 (Section 7.9 of the colouring reference), and Theorem 5.2 of [HOLT2005] (pp. 154-155) proves it for a complete table that keeps its Properties 1 to 4 and scans correctly under every relator at every live coset and under every subgroup generator at its first coset (Section 7.15 of the colouring reference).

Property 2 of [HOLT2005] is property (R1) of [HOLT2013]: $\alpha^x = \beta$ exactly when $\beta^{x^{-1}} = \alpha$. Propositions 5.1 and 5.4 of [HOLT2005] prove that a deduction and its COINCIDENCE keep the properties (pp. 153-154 and 158-159). Step 8 follows the steps of that COINCIDENCE, but no source proves that this crate's code keeps (R1), so that part stays in `UNV-19`.

The pass runs when step 4 finds no undefined entry. When a scan finds a coincidence, the pass processes it and the pushed deductions and returns to step 4. In a correct implementation the pass changes nothing, so it guards against a defect of the code-only steps, and the test "Closing pass idle" shows that those steps do their part.

Two branches guard against a failure of (R1) after a coincidence. No run has reached either, and each stays because it turns such a failure into a correct table instead of a run that does not end:

- The full rescan of step 4, which looks for a gap behind the cursor.
- The outcome "completes correctly" of a scan of step 7 whose backward trace reaches the position where its forward trace stopped. The same case in scan-and-fill (step 3) is reachable and normal.

### 7.8. What Reaching the Limit Shows

GRP-17. An error text, a documentation comment, or a document of this crate MUST NOT state that `CosetLimitReached` shows the index or the group to be infinite, because [HOLT2005] states of a run that runs out of space: "So, we learn nothing when this happens" (p. 149, item 19 of Section 14.1 of the colouring reference).

The documentation of `CosetLimitReached` states that the run defined the limit and needed more, and that a larger limit may or may not finish.

### 7.9. Determinism and Cost

GRP-18. The returned table MUST be a function of the presentation, the subgroup words, and the limit alone, because callers compare tables across runs, and a table that depends on a hash seed, a thread schedule, or a clock cannot be compared. The enumeration therefore iterates no hash map, uses no randomness, and starts no thread.

For a given procedure "there is no computable bound, in terms of length of input and a hypothetical index, to the number of cosets which need to be defined" ([CANNON-HAVAS1992] Section 2.2, p. 3, Section 7.15 of the colouring reference).

### 7.10. Low-Index Search

GRP-30. `count_colourings`, `colourings`, and `colourings_of_index` MUST find one class table for each class by the runs of Sections 7.11 and 7.14, and MUST then expand each class table into the standard tables of all the subgroups of its class as Section 7.13 states, keeping only those of the requested set (GRP-43 and GRP-44), because every subgroup of finite index is its own colouring (`DEC-37`), and searching by class keeps the search tree small through the first-in-class test.

The search follows the LOWINDEXSUBGROUPS, DESCENDANTSUBGROUPS, TRYDESCENDANT, and FIRSTINCLASS of [HOLT2005] pp. 191-194, whose FIRSTINCLASS is the FIRST_CONJ of [SIMS1994] pp. 208-209 (Section 7.17 of the colouring reference). It departs from them in five ways, each a code-only part under `UNV-19`:

1. Every entry that a scan deduces is pushed on the deduction stack (GRP-31), as the JOIN of [SIMS1994] pushes the entry that it writes (pp. 177 and 234).
2. Every relator is used for deductions, with no split into short and long relators, as in Sims's Example 6.1.
3. A leaf check scans every relator at every coset of a complete table (GRP-33). It is lines 2 to 5 of DESCENDANTSUBGROUPS with every relator in place of the long ones ([HOLT2005] p. 192).
4. An undo trail replaces the copy of the table at each candidate, with an explicit stack of frames and no recursion (GRP-21).
5. The search takes no subgroup argument.

The search reuses the table layout of Section 6.1 and the conjugate lists of Section 7.2. It needs no coincidence processing, because it never eliminates a coset ([HOLT2005] p. 190).

How conjugate subgroups relate to colourings is open in the colouring reference (Section 3.4 and items 1 to 3 of Section 14.1), and it is part of `UNV-17`.

### 7.11. Steps of a Run

A run of bound $n$ runs these steps. The column "Code-only part" names what only this design, SymPy, or SymmHub states at step level, and `UNV-19` covers it. The page numbers of the sources are those of Section 7.17 of the colouring reference:

| Step | What | Source | Code-only part |
| --- | --- | --- | --- |
| 1 | Check the limits of Section 15 as `enumerate` does in its step 1, expand and cyclically reduce each relator, drop it when empty, and form the conjugate lists of Section 7.2. The rule of Section 7.5 is not applied, because a candidate that breaks a one-letter relator fails at the scan of that relator | Step 1 of Section 7.3 | None |
| 2 | Start with one row, coset 0, with every entry undefined, an empty trail, and a stack of frames that holds the root | [HOLT2005] pp. 190-191, [SIMS1994] pp. 253-254 | The trail and the frames |
| 3 | At a node, find the first undefined entry $(c, x)$, by rows and within a row by columns, from the slot at which its parent branched | [HOLT2005] p. 192, [SIMS1994] pp. 253-254 | Starting at the slot of the parent, before which every entry is defined |
| 4 | If no entry is undefined, the table is complete with $r$ rows. Keep it only if the run keeps tables of $r$ rows (Section 7.14). Run the leaf check of GRP-33, relabel the table as Section 6.2 states, and pass it to the expansion of Section 7.13 | [HOLT2005] p. 192, lines 2 to 5, [SIMS1994] p. 253 | The leaf check with every relator, and the relabelling |
| 5 | Otherwise try each candidate $d$ in this order: each existing coset in increasing order whose entry $d^{x^{-1}}$ is undefined, $d = c$ included, then a new coset $r$ when the table has $r < n$ rows. For a candidate, note the length of the trail and the number of rows, write $c^x = d$ and $d^{x^{-1}} = c$, push $(c, x)$, and process the deductions as GRP-31 states. On a contradiction, or when the first-in-class test of GRP-32 returns false, undo to the noted length and number of rows. Otherwise descend to the new node at step 3 | [HOLT2005] p. 192, [SIMS1994] p. 254, [HULPKE2010] p. 79 | The undo trail, and the processing of GRP-31 |
| 6 | When a node has no candidate left, return to its parent and try the next candidate of the parent. The run ends when the root has none left, or when it reaches a limit of Section 7.12 | [HOLT2005] pp. 191-192 | The stack of frames |

A frame holds the slot of its branch, the next candidate, the length of the trail, and the number of rows. Undoing sets each slot of the trail above the noted length back to undefined and restores the number of rows.

GRP-31. To process the deductions, the run MUST pop $(a, x)$ and scan every conjugate of $R_x$ at $a$ and, when $b = a^x$ is defined, every conjugate of $R_{x^{-1}}$ at $b$, as GRP-11 selects them, MUST scan every relator of the presentation, MUST write and push both entries of each deduction that a scan finds, and MUST abandon the candidate at the first contradiction, because a run that splits off the long relators or that does not push its deductions returns wrong tables without the leaf check and can take thousands of times the steps.

A scan here is the scan of step 7 of Section 7.3 without a definition and without coincidence processing, as the SCANCHECK of [HOLT2005] p. 191 and [SIMS1994] p. 254 state. That the search pushes the deductions of the relator traces is the research's inference from Sims's reference to the Felsch strategy, which no source states (item 23 of Section 14.1 of the colouring reference).

GRP-32. The first-in-class test MUST, for each base coset $\alpha$ from 1 upward, relabel the cosets by first appearance with $\alpha$ as coset 0, reading the rows in their new order and each row by columns, and compare each relabelled entry with the entry of the original table at the same position. When either entry is undefined, or the original coset of the relabelled row is not yet known, it MUST go to the next $\alpha$. When the relabelled entry is smaller, it MUST return false, and when it is larger, it MUST go to the next $\alpha$. It returns true when every $\alpha$ is done. It MUST NOT compare an undefined entry as 0, because that rule lost classes on a prototype.

This is the rule of FIRSTINCLASS ([HOLT2005] p. 194), of FIRST_CONJ ([SIMS1994] pp. 208-209), and of SymPy's `first_in_class` (Section 7.17 of the colouring reference). That pruning a partial table loses no class is stated and argued by both books and proved by neither (item 22 of Section 14.1 of the colouring reference), so it is part of `UNV-19`.

GRP-33. Before a run passes on a complete table, it MUST scan every relator at every coset of the table and MUST discard the table, counting it in the crate-private statistics, unless every scan completes correctly, because a table that is passed on then rests on the sourced statement about closed tables (Section 7.7) and not on the code-only steps of the search.

### 7.12. Limits of a Call

GRP-29. The search MUST count one step for each read of a table entry, with no read left out: in the search for the first undefined entry of step 3 of Section 7.11, in the test of a candidate's entry $d^{x^{-1}}$ of step 5, in the read of $b = a^x$ before the scans at $b$, in a scan, in the first-in-class test, in the leaf check, in the relabellings of Section 7.13, in the filter of Section 7.19, and in the validity test of GRP-42. It MUST also count two steps for each entry that the expansion compares when it removes repeated relabellings. It MUST compare the count with the budget at each read and stop the run at the first read beyond the budget, because a count of reads bounds the time of every call and gives the same result on every machine, which a clock does not.

Two counts are the exception and are compared with the budget only once they are complete: the expansion adds the steps of a comparison after each compared table, and the validity test adds its reads after each tested relabelling. For a class table of $k$ rows and $c$ columns, a run therefore stops fewer than $2kc$ steps past the budget in a comparison and fewer than $c/2$ steps past it in a validity test.

The values are these:

| Limit | Default | Maximum | Reason |
| --- | --- | --- | --- |
| `IndexLimit` | 12 | 64 | The default is the owner's (Section 10.1 of the architecture). The maximum keeps an id within 2 digits |
| Arrangement index of `free_classes_of_index` | None, the caller gives it | 84 | `DEC-138` and `DEC-139` (GRP-47) |
| `SearchBudget` | $2^{28}$ steps | $2^{36}$ steps | `DEC-42`. The default is about half a second in a release build |
| Colourings stored by one call | 65536 | Not configurable | GRP-36 |
| Table entries stored by one call | $2^{22}$ | Not configurable | GRP-36, which bounds the stored tables at 16 MiB |

`IndexLimit::new` and `SearchBudget::new` return `LimitExceeded` for 0 or a value above `MAX`. A caller that resolves one id passes its colour count as the `IndexLimit` of `colourings_of_index`.

GRP-36. `colourings`, `colourings_of_index`, and `free_classes_of_index` MUST stop a run when storing the next colouring would make the call hold more than 65536 colourings or more than $2^{22}$ table entries, and MUST treat that stop as a stop at the budget (GRP-35), because the number of subgroups grows fast with the index, and an unbounded list exhausts memory before the budget ends the run. `count_colourings` stores no colouring, so only the budget stops it, and it can be complete to more colour counts than `colourings` on the same input.

The stored limits count only the colourings that the call stores, so a colouring that a filter drops counts toward neither. A caller cannot tell from the result whether the budget or a stored limit stopped a call. Every text that reports such a stop, in the crate and in its callers, says that the search stopped at a limit, which covers both (CLI-47 of `docs/design/cli.md`).

### 7.13. Subgroups of a Class

GRP-34. For each class table $T$ of $k$ rows, the call MUST relabel $T$ from each base coset $\alpha$ from 0 to $k - 1$ by the relabelling of Section 6.2 started at $\alpha$, keep each distinct result once as a colouring, and give each of them the class of $T$, because the conjugates of a subgroup are the stabilizers of the cosets, and their tables arise by relabelling from another base point ([HOLT2005] pp. 190 and 193, [HULPKE2010] pp. 80-81, Section 7.17 of the colouring reference).

That two distinct standard tables are two distinct subgroups is Proposition 5.6 of [HOLT2005], which `UNV-19` covers.

The expansion removes repeated relabellings by comparing each new relabelling with the distinct ones kept so far, entry by entry with an exit at the first difference, and counts the reads in steps (GRP-29). Each distinct table is represented by its first base coset.

With `All`, `Colouring::class` is the id of $T$, the table that the search kept for the class. An implementation does not compute the least id of the class after the expansion instead, because that would hide a defect of the first-in-class test.

GRP-43. With `ColouringSet::Valid`, the expansion of GRP-34 MUST test each relabelling by GRP-42 and MUST drop one that is not valid before it stores or counts it, and the runs of Sections 7.11 and 7.14, the first-in-class test, and the leaf check MUST stay as they are for `ColouringSet::All`, because validity belongs to one subgroup and not to its class: a class table that is not valid can have valid conjugates, so a filter on the class tables would lose valid colourings.

The filter MUST also meet these requirements:

- A class with no valid subgroup gives no colouring, adds nothing to `ColouringCounts::classes`, and takes no id.
- The class of a kept colouring is the id of the kept colouring of its class with the least base coset. With `Valid`, $T$ may be dropped, and the class then names a kept colouring, never a table that the call does not return.
- A check that compares counts, in the crate or in its tests, takes both sides from the same set.

GRP-44. With `ColouringSet::ValidClasses`, the expansion MUST filter as GRP-43 states and MUST keep, for each class that has at least one valid subgroup, exactly one colouring, the valid relabelling with the least base coset, because the owner decided that the command line lists one valid colouring for each class (`DEC-37`). That colouring is the one that names the class under `Valid`. The expansion MAY stop at the first valid relabelling of a class, because the later relabellings change neither the kept colouring nor its class.

### 7.14. One Run, Then Runs by Index

GRP-35. `count_colourings` and `colourings` with the limit $N$ MUST first run once with the bound $N$, keeping every complete table. When that run ends, the call is complete to $N$. When that run stops at a limit of Section 7.12, the call MUST discard what the run found and run the bounds $k = 1, 2, \ldots, N$ in turn, keeping from run $k$ only the tables of exactly $k$ rows, on one fresh budget of the same size that these runs share. When run $k$ stops at a limit, the call is complete to $k - 1$, and it MUST return every colouring of the colour counts 1 to $k - 1$ and nothing of a colour count of $k$ or above. A depth-first run that stops early cannot tell which colour counts it finished, while a run of bound $k$ that ends has found every table of $k$ rows.

`colourings_of_index` with the colour count $k$ runs the bound $k$ once and keeps only the tables of exactly $k$ rows. When the run ends, `is_complete()` of the result is true. When it stops at a limit, `is_complete()` is false and the list is empty.

An error text, a documentation comment, or a document of this crate MUST NOT state anything about the colourings of a colour count above `complete_to()`, or about any colouring when `is_complete()` is false, because a stopped run shows nothing about them. A `ColouringsOfIndex` states nothing about any colour count other than its own. A call that stops at a limit returns its result and not an error.

Both phases count steps, so a call takes at most twice the budget, plus the overshoot of GRP-29 in each phase and the uncounted sort of Section 15.

With the default limit and budget, the search on a triangle group whose corner orders are all near 100, such as `*(100)(100)(100)`, stops at the budget before the index limit of 12, because each scan of a long power relator reads up to 200 entries (item 6 of Section 14.3).

### 7.15. Colouring Ids

GRP-37. The colourings of one colour count of the set MUST be ordered by the lexicographic order of their standard tables, compared entry by entry in row-major order over all columns, and the id of a colouring MUST be the colour count in decimal, from 1 to 64 without a leading zero, followed by the rank of the colouring in that order among the colourings of that colour count in the set, from 1, written in lower-case bijective base 26 with 1 to 4 letters. An id MUST be assigned only within a colour count that the call is complete to. This makes the id a function of the presentation and the set alone, independent of the limit, the budget, the order in which a run finds the tables, and the thread schedule of the caller.

The ranks have no gap in any set (`DEC-71`), so an id names a colouring of one set, and the same text can name another colouring, or none, in another set. The command line uses `ValidClasses`. Proposition 8.7 of [SIMS1994] proves that this order is the lenlex order of the automata (p. 136, Section 7.14 of the colouring reference).

Bijective base 26 writes the ranks 1 to 26 as `a` to `z`, 27 as `aa`, 702 as `zz`, 703 as `aaa`, and 475254 as `zzzz`. GRP-36 bounds a stored list at 65536 colourings, so every rank has 4 letters or fewer.

`ColouringId` writes and reads this text, which this grammar in the notation of [RFC5234] defines:

```abnf
colouring-id = colour-count 1*4letter
colour-count = %x31-39 [DIGIT]     ; 1 to 99, then checked to be at most 64, or 84 for an arrangement id
letter       = %x61-7A             ; a to z
```

`FromStr` accepts only this text with a colour count from 1 to 64, and returns `InvalidColouringId` for anything else. It does not check that a colouring with the id exists, which only a search can tell.

GRP-48. `ColouringId::parse_arrangement` MUST accept exactly the text of the grammar above with a number from 1 to 84, the arrangement index limit of GRP-47, and MUST return `InvalidColouringId` with the text of Section 8.2 for anything else, and `FromStr` MUST keep the limit of 64, because the ids of `free_classes_of_index` reach the index 84 while every colouring id keeps its range, and one grammar in this crate keeps the command line from reading an id that the search cannot rank.

The id depends on the order of the generators, and so for a side presentation on the numbering of the sides of the domain. A change of `escher-domain` that renumbers the sides of a domain therefore renames its ids without an error, which is why the side numbering is part of the contract of `escher-domain` (DOM-37 of `docs/design/domain.md`). That the id does not depend on how the relators are written rests on Proposition 5.6 of [HOLT2005], under `UNV-19`.

### 7.16. Colour of a Sample

GRP-38. `Colouring::colour_of` MUST start at coset 0 of the colouring's own table, MUST then apply, for each side index of the slice in reverse order, the column of the inverse of the generator of that side, and MUST return the coset reached, or `None` when a side index names no generator of the table, because the fold finds the sides of a tile in the order in which their generators multiply, and the first of them acts last on the cosets. `CosetTable::image_by_sides` is the one implementation of the rule in the workspace and takes the start coset. `colour_of` calls it with coset 0, and `escher-render` calls it for each coset when it closes a ring (Section 5.41 of `docs/design/render.md`).

For a fold that applies the sides $i_1, \ldots, i_n$ in that order, the sample lies in the tile $gF$ with $g = s_{i_1} s_{i_2} \cdots s_{i_n}$, where $s_i$ is the generator of side $i$, which stands for $P_i^{-1}$ (Section 5.3 of the architecture). `colour_of` returns the number of the right coset $S g^{-1}$ of the subgroup $S$ of the table, which the trace of $g^{-1} = s_{i_n}^{-1} \cdots s_{i_1}^{-1}$ from coset 0 reaches under the right action of GRP-9. The empty slice gives coset 0, the colour of the fundamental domain itself.

No source states this rule. That the product of the generators of the fold's sides, in fold order, maps the domain onto the tile of the sample, and that the number of $S g^{-1}$ names the left coset $gS$ by which Section 5.4 of the architecture colours the tile $gF$, are both part of `UNV-17`. Lemma 2.1 of [FRETTLOH2008] proves a coset colouring perfect only for the triangle tiling $T_{p,q}$ under $G_{p,q}$ (Sections 4.1 and 4.2 of the colouring reference).

On samples of a prototype, which is no proof, the rule gave a perfect colouring on every class. Tracing the word forwards was not perfect on the classes that are not normal, and tracing in reverse without the inverse gave the mirror image of the right colouring on rotation domains.

Because the first letter of $g$ acts last, a caller cannot carry one coset forward through the fold. It records the side indices and calls `colour_of` once for each sample (RND-38 of `docs/design/render.md`).

### 7.17. Determinism of the Search

GRP-39. The result of `count_colourings`, `colourings`, and `colourings_of_index` MUST be a function of the presentation, the set, the limit, and the budget alone, and the colourings of each colour count up to `complete_to()` MUST NOT depend on the limit or the budget, because `escher info` lists the ids that `escher render` later resolves in another call with another limit (CLI-43 of `docs/design/cli.md`). The search therefore iterates no hash map, uses no randomness, starts no thread, and measures no time.

A run can find the tables of one colour count in any order, because GRP-37 sorts them after the expansion. Whether a call is complete to a colour count can depend on the order and the spelling of the relators.

### 7.18. Valid Colourings

GRP-42. A colouring MUST count as valid exactly when, for every generator $j$ of its presentation, the image of coset 0 under generator $j$ in its standard table is not coset 0, and `Colouring::contained_generator` MUST return the least generator $j$ whose image of coset 0 is coset 0, or `None` when no generator has one, because the owner's criterion of `DEC-65` speaks of adjacent tiles, which this crate cannot see, and this condition on row 0 of the table is the form of that criterion that `UNV-35` records. The test reads one entry for each generator.

The colouring with one colour is the whole group, so it is valid only for a presentation with no generator, such as the side presentation of the domain of `1`. For every other presentation, `Valid` and `ValidClasses` give no colouring of the colour count 1. `escher-scene` provides that colouring on every domain, with `ColouringSet::All` where it needs the table (`DEC-65`, SCN-6 of `docs/design/scene.md`).

Whether a domain has at most one valid colouring with 2 colours is not established by any source read (`UNV-36`). `escher-scene` relies on it to name that colouring `parity`, and the test "One valid 2-colouring" checks it.

### 7.19. Classes That Fix No Coset

`free_classes_of_index` serves the whole-face fills of `escher-render`, whose arrangements are the subgroups in whose coset table no element of the stabilizer of a face other than the identity fixes a coset (Section 5.30 of `docs/design/render.md`, `UNV-42`). The caller passes those elements as words, and this crate knows nothing of faces. For a Wythoff construction with several face types, the caller passes the union of the words of every face type (Section 5.35 of `docs/design/render.md`, `UNV-49`). A filter in the caller over `ColouringSet::All` would store every conjugate toward the stored limits of GRP-36, and `ColouringSet::ValidClasses` drops the arrangements that contain the reflection in a side (`DEC-112`, `DEC-115`).

GRP-45. `free_classes_of_index` with the colour count $k$ MUST run the bound $k$ once, as `colourings_of_index` does (GRP-35), with the runs, the first-in-class test, and the leaf check of `ColouringSet::All`, MUST keep a class table $T$ of exactly $k$ rows only when no word of `stabilizer` fixes a coset of $T$, that is when `trace(a, w)` differs from $a$ for every coset $a$ and every word $w$, MUST keep no other relabelling of the class, MUST rank the kept tables by GRP-37 among themselves, from `a` with no gap, and MUST give each kept colouring its own id as its class, because the filter reads only the permutations of the table, which a relabelling of the cosets renames without changing whether a coset is fixed, so one table decides for every subgroup of its class (GRP-34), and the stored limits of GRP-36 then count only the kept tables.

A stop at a limit gives `is_complete()` false and an empty list, and claims nothing, as for `colourings_of_index`. An empty list of words keeps every class of the colour count. The empty word fixes every coset, so a list that holds it keeps none. The words are traced as given, without reduction, so a word that appears twice is read twice, which changes no result.

Each call ranks only the tables of its own index, so the ids of different indices never collide, and the ids of one index do not depend on the calls at other indices (GRP-37, GRP-39). SCN-9 and SCN-10 of `docs/design/scene.md` state at which indices `escher-scene` calls the function.

GRP-47. `free_classes_of_index` MUST accept an index from 1 to 84, the arrangement index limit, which `ColouringId::MAX_ARRANGEMENT_INDEX` publishes, and MUST return `LimitExceeded` with the text of Section 8.2 for 0 or an index above 84 before it checks the words of GRP-46 and before any allocation, and every other function of this crate MUST keep the limit of 64 of `IndexLimit`, because the owner decided that the limit is raised for the least index of `*732` with `111` unless the tests then run too long (`DEC-138`, `DEC-139`), a limit raised for every search would let `--max-colours` above 64 send the colouring search to indices at which it spends its budget sooner, and a check of the index before the words refuses at once a face whose stabilizer is above the limit of the words, where the index is always above 84. The tests that carry this limit stay within the bound on their run time that Section 5.26 of `docs/design/poc-plan.md` states.

With faces at corners of order at most 42, which every index within the limit needs, the union of the words of three face types holds at most $3 \cdot 83 = 249$ words of at most 83 letters each, within the limits of GRP-46.

GRP-46. `free_classes_of_index` MUST check the words of `stabilizer` against the limits of the subgroup generators of `enumerate`, at most 256 words of at most 4096 letters each (Section 15), and that every letter names a generator of the presentation, in this order: the number of words, then each word in order, its length before its letters, then the expanded relator letters, and MUST return `LimitExceeded` or `InvalidWord` with the texts of Section 8.2 before any allocation that depends on them, because the words come from the caller.

## 8. Errors

### 8.1. Structure

GRP-22. The crate MUST implement `Error` as ERR-1 of the coding standard requires, as an opaque struct that carries the operation that failed, with `kind()` returning a `Copy`, `#[non_exhaustive]` `ErrorKind`, and its `Display` text MUST be `cannot `, the operation, `: `, and the text of Section 8.2, because callers match on the kind, and `escher-cli` prints the text as a diagnostic that its snapshots fix.

`Error` has two private fields:

- `operation`: A `&'static str`, which is `"build presentation"` for `Relator::new`, `Presentation::new`, and `conway_presentation`, `"enumerate cosets"` for `enumerate` and `CosetLimit::new`, `"search subgroups"` for the four search functions, `IndexLimit::new`, and `SearchBudget::new`, and `"read colouring id"` for the `FromStr` of `ColouringId` and for `ColouringId::parse_arrangement`.
- `detail`: A private enum with one variant for each cause, carrying the numbers that its text shows.

`kind()` computes the kind from `detail` with a `match` that has no wildcard arm (TYPE-3 and TYPE-7 of the coding standard). No error of this crate has a cause, so `source()` returns `None`.

The error never holds a generator name, a word, or the text of a rejected colouring id, because these come from the user and may hold control characters. It shows positions, which count from 1, and numbers, and for `UnsupportedSignature` the canonical string of the signature, which is ASCII.

### 8.2. Kinds and Text

| Kind | When | Text after the prefix, for example |
| --- | --- | --- |
| `InvalidPresentation` | An empty relator base, an exponent of 0, a bad or repeated name, or a relator letter outside the generators | `the relator base is empty`, `the relator exponent is 0`, `generator name 3 is not a letter followed by up to 31 letters and digits`, `generator name 4 repeats generator name 2`, `relator 3 uses a generator that the presentation does not have` |
| `InvalidWord` | A subgroup generator, or a word of `stabilizer` (GRP-46), with a letter outside the generators | `subgroup generator 2 uses a generator that the presentation does not have`, `stabilizer element 2 uses a generator that the presentation does not have` |
| `LimitExceeded` | An input limit of Section 15, or a coset limit out of range | `the relator base has more than 4096 letters`, `the presentation has more than 256 generators`, `the presentation has more than 1024 relators`, `the subgroup has more than 256 generators`, `subgroup generator 2 has more than 4096 letters`, `the relators expand to 120011 letters, more than 65536`, `the coset limit 0 is not between 1 and 1048576`, `the coset limit 1048576 times 32 columns is more than 16777216 table entries` |
| `LimitExceeded`, for the search | An index limit or a search budget out of range | `the index limit 0 is not between 1 and 64`, `the search budget 0 is not between 1 and 68719476736` |
| `LimitExceeded`, for `free_classes_of_index` | An index of 0 or above 84 (GRP-47), more than 256 words, or a word of more than 4096 letters (GRP-46) | `the arrangement index 85 is not between 1 and 84`, `the stabilizer has more than 256 elements`, `stabilizer element 2 has more than 4096 letters` |
| `CosetLimitReached` | Step 5 of Section 7.3 needs a coset after `limit` were defined | `the enumeration defined 16384 cosets without finishing` |
| `UnsupportedSignature` | A signature with an infinite order | `the signature *(inf)22 has an infinite order` |
| `InvalidColouringId` | A text that is not a colouring id of Section 7.15, or for `parse_arrangement` not an arrangement id (GRP-48) | `the colouring id is not a colour count from 1 to 64 followed by 1 to 4 lower-case letters`, `the arrangement id is not an index from 1 to 84 followed by 1 to 4 lower-case letters` |

When an input has more than one fault, each operation returns the first in a fixed order. Sections 4.2 and 4.3 give the order of `Relator::new` and `Presentation::new`. `enumerate` checks the number of subgroup generators, then each subgroup generator in order, its length before its letters, then the expanded relator letters, and then the table entries. The three search functions with a `ColouringSet` check only the expanded relator letters, because their other arguments are valid by construction. `free_classes_of_index` checks its index first (GRP-47), and then its words, in the order of GRP-46.

## 10. Testing

### 10.1. Tests

The tests form these layers:

| Layer | Oracle | What it catches |
| --- | --- | --- |
| Worked examples | The printed tables and indices of Section 10.2, and $2/\chi$ for every spherical signature | A wrong step, a wrong standard form, and a wrong relator in a Conway presentation |
| Table laws | Property tests over random presentations: the laws of a coset table, and equal tables after the relators or subgroup generators are rearranged | A table that breaks a law or depends on the order of the input, and a panic |
| Run statistics | Unit tests that read crate-private state, among them "Closing pass idle", which asserts that the closing pass changes nothing and the rescan of step 4 finds no gap, at the default cap and at a cap of 1 | A code-only step that leaves work to the closing pass, a lost rule of Section 7.5, and a duplicated conjugate |
| Limits | Each limit of Section 15 at its value and one above it, and infinite groups at a small limit. Unit tests pin the capacities of Section 15 | A limit off by one, a count of live cosets, and a vector that doubles beyond the memory bound |
| Search fixtures and published counts | The printed class tables and counts of Section 10.2, and `enumerate` on the Schreier generators of each colouring. "First in class" runs the test of GRP-32 on printed partial tables | A lost class, a class table that is not the least, and a wrong count |
| Search properties | Property tests: "Least in class", "Pruning", which compares the first-in-class test on every node with the test on complete tables only, and "Leaf statistics", which asserts that the leaf check discards no table | A pruning that loses a class, a step whose fault only the leaf check hides, an id that depends on the run, and a wrong `complete_to()` |
| Valid colourings | The colourings of `Valid` and `ValidClasses` against a filter over `All`, and "One valid 2-colouring" | A filter on the class tables, an id ranked in another set, and a class that keeps none or two colourings under `ValidClasses` |
| Free classes | "Free filter" compares `free_classes_of_index` with a filter over `All`. "Arrangement index limit" checks the index 84 on `*732` and the refusals of GRP-47 | A filter that misses a word or a coset, an id ranked among all subgroups, and a limit checked after the words |
| Colour rule | "Colour rule" asserts that `colour_of` of a side $i$ followed by a sequence $u$ is the image of `colour_of(u)` under `Letter::inverse_of(i)` | A `colour_of` that does not follow GRP-38 |
| Failure paths and text | Every error kind and text of Section 8.2, and the text forms of Sections 4.4 and 7.15 | A missing check, a wrong order of checks, and a changed text |

The tests that compare the search with a source use `ColouringSet::All`, because the sources count or print every subgroup. Some single cases of the table tests also run as tests of their own (item 9 of Section 14.3).

GRP-24. The worked examples of Section 10.2 and the property test "Closing pass idle" MUST stay in the crate while `UNV-19` is open, because they are what checks the steps that only code states, and without them a change to a step that keeps every order right but breaks a table can pass.

GRP-41. The search fixtures of Section 10.2, the comparisons with the tables of [FRETTLOH2008], and the tests "Least in class", "First in class", "Pruning", "Leaf statistics", and "Search agrees with enumeration" MUST stay in the crate while `UNV-19` is open, and "Colour rule" MUST stay while `UNV-17` is open, because a defect that keeps every count right, such as keeping the greatest table of each class, passes every other test. The caller that has the fold asserts, on the samples of a rotation domain, that the colour of $P_i^{-1} x$ is the image of the colour of $x$ under `Letter::inverse_of(i)`, because only that assertion, or a golden image of a chiral colouring, tells the colouring of GRP-38 from its mirror image.

### 10.2. Worked Examples

The fixtures of the enumeration and of the search are those of Section 7.20 of the colouring reference. A test compares each as a standard table, with 1 subtracted from every number where the source numbers from 1, and with the source's columns mapped to the order of Section 6.1. Where the source prints only rows, an index, or counts, the test asserts only that. A source with one column for an involution $x$ gives the column of $x^{-1}$ equal to that of $x$.

The fixtures of SymPy come from doctests of the HLT enumeration, so only their standard rows and indices transfer to this design, and not their counts of cosets defined. The table that [HOLT2013] p. 15 prints for $\langle xy \rangle$ is, under the right action of this design, the standard table of $\langle yx \rangle$, so that fixture asserts the table for $\langle yx \rangle$ and only the index for $\langle xy \rangle$. The tables of [SIMS1994] Example 9.2 are in one lexicographic order over all entries, while ids order by colour count first.

### 10.3. Parts That No Test Detects

No test fails when one of these parts is removed, and each stays for the reason given:

- The scan at $b$ of Section 7.4. GRP-11 follows Hulpke's rule, which scans there.
- The push of a coincidence, and the closing pass, in an implementation that has no other defect. Both stay for the reasons of GRP-12 and GRP-14.
- Replacing the cosets of resumed traces by their representatives in scan-and-fill. The row of a removed coset is not updated after the removal, so its entries can be stale.
- The leaf check of the search. It stays for the reason of GRP-33.

## 12. Dependencies

GRP-23. The crate MUST declare `escher-signature` and `thiserror` as its only normal dependencies and `proptest` and `escher-reference` as its only dev-dependencies, because each further dependency adds build time, licence obligations, and supply-chain risk (DEP-2 of the coding standard), and no usable crate for presentations or coset enumeration exists (Section 14 of `docs/research/rust-ecosystem.md`).

`proptest` has `default-features = false` and the feature `std`. The crate declares no Cargo feature. `algebraeon-groups` is under GPL-3.0-only, and no code is copied from it.

## 13. Unverified Statements

PLAN-3 of the plan requires this list. Each row names an unverified statement of Section 7 of the plan that the code relies on, the sections of this document that rely on it, and what the code does about it:

| Label | What the code relies on | Relied on in | What the code does |
| --- | --- | --- | --- |
| `UNV-19` | The steps that only this design, SymPy, or SymmHub states, which the columns "Code-only part" of Sections 7.3 and 7.11 list (item 23 of Section 14.1 of the colouring reference). It also covers four statements that the sources make without a proof for this crate's code: that the coincidence processing keeps (R1), that the code terminates for a finite index, the bijection between subgroups and lenlex standard tables (item 26), and that pruning a partial table by the first-in-class test loses no class (item 22). It covers the indices of the worked examples that no source states (item 25) | 6.2, 7.1 to 7.7, 7.10 to 7.15, 10.2 | Ends every run of `enumerate` with the closing pass of GRP-14, and passes on a table of the search only after the leaf check of GRP-33, so a returned table rests on the closed-table statements of the sources. Bounds every run by a limit, so termination never depends on the statement. The tests of GRP-24 and GRP-41 check the steps, the bijection, and the pruning on their inputs |
| `UNV-17` | The rule of GRP-38: that the product of the generators of a fold's sides in fold order maps the domain onto the tile of the sample, that the right coset $S g^{-1}$ numbers the left coset $gS$ of Section 5.4 of the architecture, and that the coset colouring is perfect for a group that Lemma 2.1 of [FRETTLOH2008] does not cover. Also how conjugate subgroups relate to colourings (Section 3.4 and items 1 to 3 of Section 14.1 of the colouring reference) | 6.1, 7.10, 7.16 | Implements the rule once, in `image_by_sides`. "Colour rule" pins the code to the rule, and the assertion of GRP-41 on the samples of `escher-render` checks the rule on rotation domains. With `All`, lists every subgroup of finite index as its own colouring (`DEC-37`), whatever the relation of the conjugates |
| `UNV-35` | That a colouring is valid under the owner's criterion of `DEC-65` exactly when no side generator fixes coset 0 of its table | 7.13, 7.18 | Tests the condition of GRP-42 on row 0 of each table, in `contained_generator` only. "Valid neighbours" of `escher-render` checks the equivalence on samples |
| `UNV-36` | That a domain has at most one valid colouring with 2 colours | 7.18 | No code of the crate depends on it. "One valid 2-colouring" checks the statement on its inputs |
| `UNV-22` | The Conway presentation of a boundary without corners in general | 5.2 | Implements the reading of GRP-7. The enumeration of the spherical signatures checks `*`, `n*`, and `2*n` against $2/\chi$ |

The crate does not rely on `UNV-32`, which concerns the side presentation of `escher-domain`, but a wrong letter order of a cycle relator there would give the colourings of another presentation without an error.

## 14. Assumptions and Points for the Owner

### 14.1. Assumptions

These readings of this design rest on no sentence of a source. Each names what checks it or what would settle it:

- A relation $u = v$ of [CH] is the relator $u v^{-1}$. SymmHub's code does the same (Section 12.8 of the SymmHub reference). The orders of the spherical signatures check it, and a source that states the conversion would settle it.
- The groups of the Euclidean and hyperbolic signatures `*632`, `2222`, `o`, and `*732` are infinite, so their enumeration reaches any limit. A test relies on it. A source that states that a Euclidean or hyperbolic orbifold group is infinite would settle it.
- Writing each entry of a one-letter relator when its row is created gives the same table as finding the entry by a scan. The closing pass checks it. A source that treats a relator of one letter, or Lean, would settle it.
- The mirror of a class of a rotation side presentation, the class of the table whose generator and inverse columns are swapped, is the class that Frettloh identifies with it as conjugate in $G_{p,q}$ (Section 5.4 of the colouring reference). No source states it, and the comparison with Table 2 of [FRETTLOH2008] relies on it.
- The single case of $S_3 = \langle x, y \mid x^2, y^3, (xy)^2 \rangle$ asserts 1, 1, and 3 colourings of 1 to 3 colours and 3 classes, which no source of the colouring reference prints. A source that prints the subgroups of $S_3$ with their indices would settle it.
- The generators $c$, $b$, and $a$ of [FRETTLOH2008] are $s_0$, $s_1$, and $s_2$ of the Coxeter presentation of `*pqr`, $\langle s_0, s_1, s_2 \mid s_0^2, s_1^2, s_2^2, (s_0 s_1)^p, (s_1 s_2)^q, (s_2 s_0)^r \rangle$. The relators of $G_{p,q}$ (Section 5.1 of the colouring reference) match under this reading, and the comparison with Table 1 relies on it.
- A generic sample has a trivial stabilizer, so the fold of a sample names one tile. GRP-38 relies on it.

### 14.3. Points for the Owner

None of these blocks the crate. Each states what the design does until the owner decides:

1. Time of an enumeration. No limit of the crate bounds the time of a run, and `escher-cli` cannot reach a slow input (Section 15). The design accepts this residual risk. The alternative is a work budget in letter steps with its own error kind.
2. Strategy and maximum limit. The design proposes Felsch with a maximum limit of 1048576 (`DEC-33`). The alternative is another maximum, or HLT as a second strategy. The default limit of 16384 is the owner's decision (`DEC-69`).
3. Cosets. The tables use right cosets, as every source does, while a colouring uses left cosets (`DEC-36`). The alternative is tables of left cosets, which no enumeration source supports.
4. Names. The design proposes ASCII names numbered by kind (`DEC-34`). The alternative is the letters of [CH], such as `P`, `Q`, and `lambda`, with indexes.
5. Search budget. The design proposes $2^{28}$ steps (`DEC-42`). The alternative is $2^{29}$ steps, which completes more colour counts for the triangles with orders near 100.
6. Long power relators. The search at the default limit stops early for triangle groups whose corner orders are all near 100 (Section 7.14). The design accepts this. The recorded idea is to scan a power relator $w^e$ by the cycle of $w$ at the coset, with a test that the length of the cycle divides $e$. It is unmeasured and would need its own design and tests.
7. Reference counts. The tests compare the search with printed counts only. The alternative is fixtures generated offline with GAP or `low_index` and committed as data with their provenance, which would cover the Euclidean groups that no printed table covers.
8. A higher limit can complete fewer colour counts. When the one run at the limit $N$ stops, the runs by index share one budget (GRP-35), so a call with a higher limit can complete fewer colour counts than a call with a lower limit whose one run ends. The design accepts this.
9. Tests kept for a reason that does not apply. TQ-11 of `docs/design/tooling.md` puts them to the owner, including the single cases of Section 10.1.

## 15. Security Considerations

The caller can pass any value of the public types from an untrusted party.

GRP-19. The crate MUST enforce the limits of this table, return `LimitExceeded` when an input exceeds one, and check each limit before any allocation that depends on it, because the input is untrusted, and an unchecked size lets one call allocate without bound:

| Limit | Value | Reason for the number |
| --- | --- | --- |
| Generators of a presentation | 256 | The `u8` index of a letter. A signature of size 64 gives at most 128 Conway generators |
| Relators of a presentation | 1024 | The Conway presentation of a signature of size 64 has at most 129 relators |
| Letters in a relator base | 4096 | The global relator of a Conway presentation has at most 64 letters |
| Generator name | 1 to 32 bytes, `[A-Za-z][A-Za-z0-9]*`, unique | Section 4.3 |
| Subgroup generators | 256 | A choice of this design |
| Letters in a subgroup generator | 4096 | The same bound as a relator base |
| Expanded relator letters, summed over the relators, checked by `enumerate` and the search | 65536 | Sized for orders up to 1000, such as the 2023 letters of `*(1000)32`, and kept by the owner (`DEC-69`) |
| Cosets | `CosetLimit::MAX`, 1048576 | Section 6.3 |
| Table entries, limit times columns | $2^{24}$ | Bounds the table at 64 MiB and its relabelled copy at as much |
| Index, steps, stored colourings, and stored table entries of a search | Section 7.12 | Section 7.12 |

GRP-20. The memory of one call of `enumerate` MUST stay within the bound of this section, the table, the representatives, and the coincidence queue MUST grow with their capacities capped at limit times columns, limit, and limit, and the vectors of the relabelling MUST be allocated at their exact sizes, because a vector that doubles its capacity can allocate up to twice what the limit allows, and the bound is what a caller relies on when it chooses a limit.

For a limit $L$, $c$ columns, $E$ expanded relator letters, $W$ letters of the subgroup generators in total, and $S_{max}$ the largest deduction stack of the run, the memory of a call is at most

$$\max(4 L c + 8 L + 16 S_{max},\ 8 L c + 12 L) + 24 E + 2 W$$

bytes beyond its inputs. The run has two phases, and the larger of them sets the first term:

- The enumeration: the table, $4 L c$, the representatives and the coincidence queue, $4 L$ each, and the deduction stack, whose entries take 8 bytes and whose capacity stays below twice $S_{max}$, because it grows by doubling.
- The relabelling of Section 6.2: the stack and the queue are freed before it starts. The table and its relabelled copy, $4 L c$ each, stay with the representatives, the label map, and the order list, $4 L$ each.
- Both phases: the stored relators and their conjugate lists, $24 E$, and the subgroup generators as columns, $2 W$.

The table, the representatives, and the queue each grow to the smaller of twice their length and their cap, and never below what the next entry needs. At the maxima the bound is about 143.5 MiB, and at the default limit with the most columns, 512, about 68 MiB. Step 1 makes short-lived allocations outside the formula, before the table exists, of less than 1 MiB for the relator and prefix-function buffers, and one set of slice references.

$S_{max}$ exceeds the cap of 65536 only by the entries that one coincidence or one lookahead pushes before the next check of the cap (Section 7.6).

GRP-40. The memory of one call of `count_colourings`, `colourings`, or `colourings_of_index` MUST stay within the bound of this section, with the table, the trail, the deduction stack, and the frames of each run allocated at the size that the bound of that run sets, which is at most the index limit, because the stored limits of GRP-36 bound only the output, and a vector that doubles can exceed the bound.

For an index limit $L$, $c$ columns, $E$ expanded relator letters, $T \leq 2^{22}$ stored table entries, and $M \leq 65536$ stored colourings, the memory of a call is at most

$$24 E + 20 L c + 4 L^2 c + 12 L + 4 T + 160 M$$

bytes beyond its inputs, with these terms:

- $24 E$: the stored relators and their conjugate lists, as GRP-20 states.
- $20 L c$: the table of the run, $4 L c$, the trail in slots of 32 bits, $4 L c$, the deduction stack with a capacity of $L c / 2$ entries of 8 bytes, and the frames with a capacity of $L c / 2$ frames of 16 bytes.
- $4 L^2 c$: the scratch of the expansion of Section 7.13, at most $L$ tables of $L c$ entries.
- $12 L$: the label map and the order list of the relabelling, and the list of the distinct base cosets of the expansion.
- $4 T + 160 M$: the stored tables, and the fixed part of each stored colouring. A pending colouring takes 48 bytes in a list that grows by doubling, so up to 96, the ids of the class tables up to 8, and a returned `Colouring` 56, in a list allocated at its exact length while the pending list is consumed.

$T$ and $M$ are the largest numbers held at any moment of the call. While a run that stopped at a limit is discarded, they include what that run stored. At the maxima the bound is about 36.1 MiB. `free_classes_of_index` adds $2 W$ for its words, and its scratch holds at most one table of $L c$ entries, because it expands each class from base coset 0 only.

The budget bounds the time of a search call (Section 7.14). The sort of the colourings of each colour count is not counted in steps. It reads at most $T \log_2 M$ entries, about $6.7 \times 10^7$ at the maxima.

GRP-21. The crate MUST check every arithmetic operation on a size that comes from input, MUST contain no `unsafe` code, and MUST use no recursion, because an overflow gives a wrong table without an error, and the depth of a recursion over words or cosets is set by the input.

No limit of the crate bounds the time of a run of `enumerate`. A coset limit bounds the cosets defined and not the work for each coset, which grows with the expanded relator letters, so a caller that passes long relators with a high limit can wait minutes. A caller that takes untrusted input therefore keeps the default limit. `escher-cli` cannot reach such an input, because the Conway presentation of a spherical signature of order $N$ expands to at most $2N + 11$ letters and the side presentations are short, and it does not enumerate a group whose order is above the limit (CLI-39 of `docs/design/cli.md`).

A further residual risk is that a step that only code states is wrong in a way that the closing pass does not reveal. Such a fault can only make a run define more cosets or reach its limit, under the sourced statement of Section 7.7 and the unverified statements of `UNV-19`.

## 17. References

### 17.1. Normative References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.
- [RFC5234] Crocker, D., Ed., and P. Overell, "Augmented BNF for Syntax Specifications: ABNF", STD 68, RFC 5234, January 2008, <https://www.rfc-editor.org/info/rfc5234>.

### 17.2. Informative References

The tags [CBG], [CH], [MACBEATH], and [SINGERMAN] resolve to Section 13.1 of `docs/research/orbifold-notation.md`. The tags [BROWN2011], [CANNON-HAVAS1992], [FRETTLOH2008], [GAP], [HAVAS1991], [HOLT2005], [HOLT2013], [HULPKE2010], and [SIMS1994] resolve to Section 15 of `docs/research/colourings.md`.
