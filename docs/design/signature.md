# Signature Design

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-22 |
| Applies to | `crates/escher-signature` |

## 1. Scope

This document specifies the crate `escher-signature`, the one place where the text of an orbifold signature becomes a validated `Signature` in canonical form. It covers the public surface, the input grammar, parsing, validation, the canonical form, the exact Euler characteristic, the classification, the errors, and the limits. One group has many spellings, and every later crate keys its results on the signature, so equivalent spellings have to give equal values.

`docs/design/cli.md` specifies the command line and its diagnostics, with the caret line. The Conway presentation and the colourings belong to `escher-group`, and the domain and the names of its parameters to `escher-domain`.

## 2. Requirements Language

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.1. Terminology

This document uses the terms of Section 2.2 of `docs/research/orbifold-notation.md`, such as handle, crosscap, mirror boundary, cone point, corner point, defect, bad orbifold, and frieze group, and the terms signature, canonical signature, and general non-compact signature of Section 2.1 of `docs/design/architecture.md`. It cites `docs/research/orbifold-notation.md` as the reference, `docs/design/architecture.md` as the architecture, `docs/design/poc-plan.md` as the plan, and `docs/rust-coding-standards.md` as the coding standard. A rule of Section 4.1 of the reference is cited by its bare number, such as rule 5, and a rule of Section 4.2 of this document as a reading rule.

It adds these terms:

- feature: One handle, crosscap, mirror boundary, cone point, or corner point of a signature.
- order: The integer $n \geq 2$ or the value $\infty$ of a cone point or a corner point.
- order token: The text of one order in the input: one digit, a parenthesized digit string, `(inf)`, or the infinity sign U+221E.
- canonical string: The text that `Display` writes for a `Signature` (Section 7.3).
- trivial signature: The signature with no feature, written `1`, which names the trivial group (Section 3.5 of the reference).
- compact: Having no infinite order (Section 7.1 of the reference).
- size: The number $2h + c + b + k + l$ of a signature with $h$ handles, $c$ crosscaps, $b$ boundaries, $k$ cone points, and $l$ corners, counted after every order of 1 is dropped.
- span: A byte range `start..end` of the input text, on character boundaries.
- position: The state of the scanner relative to the boundaries read so far (Section 5.1).

## 3. Public Surface

### 3.1. Items

SIG-1. The crate MUST export exactly the items of this section from its root, each through one path, and MUST give no type a public field, because a public field or a second constructor lets a caller build a `Signature` that breaks the invariants of Section 3.2 (API-10 of the coding standard).

This listing shows each public item with its signature. Bodies are omitted:

```rust
pub struct Signature { /* private */ }
// derives Clone, Debug, PartialEq, Eq, Hash
impl core::str::FromStr for Signature { type Err = Error; }
impl core::fmt::Display for Signature {}

impl Signature {
    #[must_use] pub fn handles(&self) -> u32;
    #[must_use] pub fn cone_orders(&self) -> &[Order];
    #[must_use] pub fn boundaries(&self) -> &[Boundary];
    #[must_use] pub fn crosscaps(&self) -> u32;
    #[must_use] pub fn euler_characteristic(&self) -> Rational;
    #[must_use] pub fn geometry(&self) -> Geometry;
    #[must_use] pub fn is_compact(&self) -> bool;
    #[must_use] pub fn is_frieze(&self) -> bool;
    #[must_use] pub fn is_general_non_compact(&self) -> bool;
    #[must_use] pub fn group_order(&self) -> Option<core::num::NonZeroU64>;
    #[must_use] pub fn area_over_pi(&self) -> Option<Rational>;
    #[must_use] pub fn deformation_dimension(&self) -> Option<u32>;
}

pub struct Boundary { /* private */ }
// derives Clone, Debug, PartialEq, Eq, Hash
impl Boundary {
    #[must_use] pub fn corner_orders(&self) -> &[Order];
}

pub struct Order { /* private */ }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord
impl Order {
    #[must_use] pub fn finite(self) -> Option<u32>;
    #[must_use] pub fn is_infinite(self) -> bool;
}
impl core::fmt::Display for Order {}

pub struct Rational { /* private */ }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash
impl Rational {
    #[must_use] pub fn numerator(self) -> i64;
    #[must_use] pub fn denominator(self) -> core::num::NonZeroU64;
}
impl core::fmt::Display for Rational {}

#[expect(clippy::exhaustive_enums, reason = "the three geometries of constant curvature are a closed set")]
pub enum Geometry { Spherical, Euclidean, Hyperbolic }
// derives Clone, Copy, Debug, PartialEq, Eq, Hash

pub struct Error { /* private */ }
// derives Clone, Debug, PartialEq, Eq, and std::error::Error and Display through thiserror
impl Error {
    #[must_use] pub fn kind(&self) -> ErrorKind;
    #[must_use] pub fn span(&self) -> core::ops::Range<usize>;
}

#[non_exhaustive]
pub enum ErrorKind {
    Empty,
    UnexpectedCharacter,
    UnclosedParenthesis,
    ZeroOrder,
    MultiDigitOrder,
    AmbiguousOrder,
    LimitExceeded,
    BadOrbifold,
    PositiveNonCompact,
    Overflow,
}
// derives Clone, Copy, Debug, PartialEq, Eq, Hash

pub type Result<T> = core::result::Result<T, Error>;
```

### 3.2. Meaning and Invariants

Each item guarantees its invariant by construction, so no caller checks it:

| Item | Meaning | Invariant |
| --- | --- | --- |
| `Signature` | A valid signature in canonical form | Every check of Section 6 passed, the computations of Sections 8.2, 9.3, and 9.5 did not overflow, and the features are those of Section 7.2. Two values are equal exactly when their canonical strings are equal |
| `FromStr` | The only constructor. It parses, validates, and canonicalizes | Returns an `Error` for every input that is not a valid signature, and never panics |
| `handles()` | The number of handles | 0 whenever `crosscaps()` is greater than 0, so `oox` reports 0 handles and 5 crosscaps |
| `cone_orders()` | The cone point orders | Sorted in descending order, with no order of 1 |
| `boundaries()` | The mirror boundaries | Each in the form of Section 7.2, step 4, and the list in descending order |
| `Boundary::corner_orders()` | The corner orders of one boundary, in cyclic order | May be empty, with no order of 1 |
| `Order` | A cone or corner order | Finite with $2 \leq n \leq$ `u32::MAX`, or infinite (Section 3.1 of the reference, `DEC-25`). `Ord` is the order of Section 7.1 |
| `Display` for `Order` | The text of one order | One digit below 10, `(n)` from 10, and `(inf)` when infinite |
| `Rational` | An exact rational number | The denominator is at least 1, the numerator and the denominator have no common factor, and zero is `0/1` |
| `Display` for `Rational` | `n/d`, or `n` when the denominator is 1 | For example `-1/84`, `0`, and `2` |
| `Geometry` | The result of the classification (Section 3.4 of the architecture, `DEC-26`) | A closed set, so it is exhaustive under a lint exception (API-9 of the coding standard). It has no `Display`, because the command-line text belongs to `escher-cli` |
| `Error` | Why the text is not a valid signature | `span()` lies within `0..=text.len()`, on character boundaries |

`Order` is an opaque struct over a private enum with the variants `Finite(u32)` and `Infinite`, in that order, so that the derived `Ord` puts the infinite order above every finite order. A public enum would let any crate write `Finite(1)`.

Every public type is `Send`, `Sync`, and `'static`.

### 3.3. Source Layout

The crate has these private modules, each a file named after the module:

- `src/lib.rs`: The crate-level documentation and the re-exports.
- `src/error.rs`: `Error`, `ErrorKind`, `Result`, and the private detail enum.
- `src/order.rs`: `Order`.
- `src/rational.rs`: `Rational` and the private greatest common divisor.
- `src/parse.rs`: The scanner of Section 5, which returns the raw features.
- `src/signature.rs`: `Signature`, `Boundary`, the constructor, the accessors, and `Display`.
- `src/canonical.rs`: The algorithm of Section 7.2.
- `src/classify.rs`: Sections 8 and 9.

## 4. Input Grammar

### 4.1. Formal Grammar

SIG-2. `Signature::from_str` MUST accept exactly the texts that the grammar of this section and the reading rules of Section 4.2 accept, and MUST reject every other text, without a panic, with the error kind and span that Sections 5 and 6 give, because a text that is accepted silently becomes behaviour that callers depend on, and a panic on input stops the caller's whole program (ERR-5 of the coding standard).

This grammar in Augmented Backus-Naur Form (ABNF) [RFC5234] is the authoritative definition of the accepted text. Its terminals are the Unicode code points of the text, and spans count the bytes of its UTF-8 encoding:

```abnf
signature   = 1*item
item        = handle / crosscap / mirror / order
handle      = %x6F / %x4F                  ; o or O
crosscap    = %x78 / %x58                  ; x or X
mirror      = %x2A                         ; *
order       = digit-order / paren-order / infinity
digit-order = DIGIT                        ; one digit is one order
paren-order = %x28 1*DIGIT %x29            ; ( digits )
infinity    = %x28 %x69.6E.66 %x29         ; (inf), lower case only
            / %x221E                       ; the infinity sign
```

### 4.2. Reading Rules

The grammar does not express these rules. A rule without a source is a choice of this design:

1. An order before the first `*` is a cone point (Section 3.2 of the reference).
2. An order after a `*`, with no `o` or `x` between that `*` and the order, is a corner of that boundary (Section 3.2 of the reference).
3. An order of 1 is accepted and dropped wherever it stands, except as reading rule 5 states, and reading rule 4 does not apply to it (rule 6 and Section 3.5 of the reference, `DEC-8`).
4. An order other than 1 that follows a `*` with an `o` or an `x` between that `*` and the order is ambiguous, and the text is rejected (`DEC-8`). So `*2x3` is rejected, while in `*2x*3` the second `*` opens a new boundary.
5. A digit `1` that is not in parentheses and is directly followed by another digit is rejected, so `2*12`, `11`, and `*11` are rejected.
6. `o` and `x` may stand anywhere, and `O` and `X` are accepted with the same meaning (`DEC-8`, Section 11.1 of the reference).
7. An order of 10 or more needs parentheses, because one digit is one order. A parenthesized order may also be below 10, and leading zeros are read by value, so `(07)` is 7.
8. An order of 0 is rejected, because an order is an integer of at least 2 (Section 3.1 of the reference).
9. A text in which every order is 1 and that has no other feature is the trivial signature (Section 3.5 of the reference, `DEC-8`).
10. The empty text is rejected (`DEC-8`).
11. Whitespace is rejected everywhere, including at either end, because skipping it would drop the only delimiter of a text such as `*2 3 12`.
12. Of the characters outside ASCII, only the infinity sign U+221E is accepted, and only on its own, not inside parentheses (`DEC-8`).

SIG-3. The parser MUST drop an order of 1 before it applies reading rule 4, because an order of 1 means the same under both readings, and otherwise the valid `*2x` would become the rejected `*2x1`.

SIG-4. The parser MUST reject an order that reading rule 4 calls ambiguous, because its two readings, a cone point as in SymmHub and a corner as in Section 3.2 of the reference, name different groups, and the caller cannot see which one was taken.

SIG-5. The parser MUST reject a digit `1` that reading rule 5 describes, with the kind `MultiDigitOrder`, because [CH] prints orders of 10 or more without a delimiter (Section 3.4 of the reference), so `2*12` has the readings `2*(12)` and `2*2`, and a silent choice of one names the wrong group.

Reading rule 5 detects an unparenthesized order from 10 to 19 and from 100 to 199. It cannot detect other multi-digit orders written without parentheses, so `23` always reads as two cone points. The canonical string reveals the reading that the parser took.

## 5. Parsing

### 5.1. Scanner

The parser is a hand-written scanner over `text.char_indices()` with one character of lookahead. It reads no slice by a computed index (TYPE-9 of the coding standard) and uses checked arithmetic for every count and value (TYPE-5).

Its private state is the counts of handles and crosscaps, the list of cone orders, the list of boundaries with their corner orders, the size, and the position. The position is an enum with the variants `BeforeBoundary`, `InBoundary`, and `AfterBoundary`.

`from_str(text)` runs these steps:

1. If `text.len()` exceeds 1024, return `LimitExceeded` with the span `0..text.len()`.
2. If `text` is empty, return `Empty` with the span `0..0`.
3. Read items until the end of the text:
   - `o` or `O`: add a handle, add 2 to the size, and change `InBoundary` to `AfterBoundary`.
   - `x` or `X`: add a crosscap, add 1 to the size, and change `InBoundary` to `AfterBoundary`.
   - `*`: push a new empty boundary, add 1 to the size, and set the position to `InBoundary`.
   - A digit: an order token of one character, handled as Section 5.3 states. When the digit is `1` and the next character is an ASCII digit, return `MultiDigitOrder` with the span of those two digits, and do not apply Section 5.3.
   - U+221E: an infinite order token of three bytes, handled as Section 5.3 states.
   - `(`: a parenthesized token, read as Section 5.2 states.
   - Any other character: return `UnexpectedCharacter` with the span of that character.
4. Canonicalize as Section 7.2 states.
5. Compute $\chi$ and $2\chi$ on the canonical features as Section 8.2 states. On a failure of Section 8.3, return `Overflow`.
6. Run the checks of Section 6.
7. For a spherical signature, compute the group order as Section 9.3 states.
8. For a compact hyperbolic signature, compute the deformation dimension as Section 9.5 states.

Every error after step 3 has the span `0..text.len()`. After each change to the size, the scanner returns `LimitExceeded` with the span of the current character or token when the size exceeds 64.

### 5.2. Parenthesized Tokens

A parenthesized token starts at the byte `a` of its `(`, and the scanner reads it one character at a time in these steps:

1. If the next character is an ASCII digit, read the whole run of ASCII digits. Accumulate the value in `u32` with `checked_mul(10)` and `checked_add`. On overflow, set a flag and keep reading digits.
2. Otherwise, if the next character is `i`, require `n` and then `f`. The token is then infinite.
3. Require `)` after the digits or after `inf`.
4. When a character differs from the one that a step requires, return `UnexpectedCharacter` with the span of that character. For `()` that is the `)`.
5. When the text ends before the token is complete, return `UnclosedParenthesis` with the span `a..text.len()`.

### 5.3. Order Tokens

The scanner handles an order token with the span `s` in this order. An infinite token skips steps 1 to 3:

1. If the value overflowed `u32`, return `LimitExceeded` with the span `s`.
2. If the value is 0, return `ZeroOrder` with the span `s`.
3. If the value is 1, drop the token and continue (SIG-3).
4. If the position is `AfterBoundary`, return `AmbiguousOrder` with the span `s`.
5. Add 1 to the size, with the limit check of Section 5.1.
6. Push the order to the cone orders when the position is `BeforeBoundary`, or to the last boundary when it is `InBoundary`.

### 5.4. Order of Errors

SIG-6. The parser MUST return the first error in text order, and only after the scan has finished without an error MUST it run steps 4 to 8 of Section 5.1, in that order, because a caller draws a caret under the span, and another rule would point the caret past the first problem.

## 6. Validation

The crate runs these checks, in this order, on the canonical features of Section 7.2, after Section 8.2 has computed $\chi$:

1. Bad orbifold. The check applies only when no order is infinite, because Section 7.2 of the reference states the four families for integer orders. The signature is bad when it has no handle and no crosscap and one of these holds:
   - No boundary and exactly one cone point, `m` with $m > 1$.
   - No boundary and exactly two cone points of different orders, `mn` with $m \neq n$.
   - No cone point, exactly one boundary, and exactly one corner, `*m` with $m > 1$.
   - No cone point, exactly one boundary, and exactly two corners of different orders, `*mn` with $m \neq n$.
2. An infinite order with a positive Euler characteristic, such as `(inf)`, `2(inf)`, `*(inf)`, and `*2(inf)`.

SIG-7. The crate MUST reject a bad orbifold with `BadOrbifold`, because a bad orbifold corresponds to no group (Section 7.2 of the reference, `DEC-24`), and a later crate that receives one has nothing to build.

SIG-8. The crate MUST reject a signature with an infinite order and $\chi > 0$ with `PositiveNonCompact`, because no source gives its geometry (item 15 of Section 12 of the reference), and any classification of it would be invented (`DEC-10`).

Every compact signature with $\chi > 0$ that passes check 1 is spherical, because the four families are the only signatures that do not correspond to groups (Sections 7.1 and 7.2 of the reference).

## 7. Canonical Form

No primary source defines a canonical string (Section 5 of the reference). The form of this section is a project convention under `UNV-20`, and `DEC-9` sets its outline.

### 7.1. Order of Orders

An infinite order compares above every finite order, and finite orders compare by value. So the canonical string of the frieze written `*22(inf)` is `*(inf)22`. The canonical strings, the parameter names of `escher-domain`, and the snapshots of `docs/design/cli.md` all change if this order changes. Section 15.3 puts it to the owner.

### 7.2. Algorithm

SIG-9. The constructor MUST store the features in the form that this algorithm produces, because the derived `PartialEq` and `Hash` then compare groups, and two equivalent spellings that stored different forms would give two sets of parameter names for one group (Section 5.6 of the architecture).

The input is the counts and lists of the scanner after a scan without an error. Each step names the rule of Section 4.1 of the reference that it applies:

1. Rule 6. The parser has already dropped every order of 1 (Section 3.5 of the reference).
2. Rule 5. If the crosscap count $c$ is greater than 0, set $c$ to $c + 2h$ and the handle count $h$ to 0. So `ox` gives `xxx`, and `o` alone stays `o`. The new count is computed with checked arithmetic, and a count that does not fit `u32` is a `LimitExceeded` error for the size with the span of the whole text, which the size limit of Section 16 makes unreachable.
3. Rule 1. Sort the cone orders in descending order, with the order of Section 7.1.
4. Rules 3 and 4. For a sequence $s$ of corner orders, its largest rotation is the lexicographically greatest of its rotations, and it is $s$ itself when $s$ is empty. Sequences compare element by element with the order of Section 7.1, and a proper prefix is smaller than the longer sequence, which is the order of Rust slices of `Order`.
   - If $c > 0$, replace each boundary $s$ by the greater of the largest rotation of $s$ and the largest rotation of the reverse of $s$, then sort the boundaries in descending order. Rule 4 allows the reversal of a single boundary when a crosscap is present.
   - If $c = 0$, let $A$ be the list of the largest rotations of the boundaries, sorted in descending order, and $B$ the list of the largest rotations of the reversed boundaries, sorted in descending order. Keep the greater of $A$ and $B$, compared element by element, each element a sequence compared as above. Rule 4 allows here only the reversal of every boundary at once, so `*2345*6432` gives `*6432*5234`, while `*2345*6432x` gives `*6432*5432x`.
5. Rule 2. The sort of step 4 puts the boundaries in descending order.

The largest rotation is found by comparing every rotation, which the size limit of 64 keeps cheap (SIMP-4 of the coding standard).

### 7.3. Output String

SIG-10. `Display` MUST write the canonical string of this section, and that string MUST parse back to an equal `Signature`, because `escher-cli` prints it and later crates and snapshots are keyed on it, so a string that does not round-trip makes a printed signature unusable as input.

`Display` writes the features in the order of [CH] (Section 3.2 of the reference):

1. `o` once for each handle.
2. Each cone order.
3. For each boundary, `*` and then each corner order.
4. `x` once for each crosscap.
5. `1` when nothing else was written (`DEC-8`, Section 3.5 of the reference).

Each order is written as `Display` for `Order` writes it (Section 3.2). The longest canonical string has 64 features of 12 bytes each, which is 768 bytes and below the length limit of 1024 bytes, so every canonical string parses again.

### 7.4. Properties

The canonical form has these properties. The tests check them, and no test is a proof:

| Property | Statement | What it rests on |
| --- | --- | --- |
| Round trip | Parsing the canonical string gives an equal `Signature` and the same string | The algorithm, and the text conventions of `UNV-20`: parentheses, `(inf)`, and `1` |
| Invariant | Two texts within the length limit that differ by rules 1 to 6 give equal values, or errors of the same kind | The rules are primary (Section 4.1 of the reference). The invariance of this algorithm is tested |
| Sound | Equal canonical forms name the same group | Each step applies only rules 1 to 6 |
| Separating | Different canonical forms name different groups | The statement of [CBG] that the rules are complete (Section 4.1 of the reference), and the tested invariance |
| Infinite orders | An infinite order is permuted, rotated, and reversed like a finite one | No source states rules 1 to 4 for infinite orders (Section 15.1) |

## 8. Euler Characteristic

### 8.1. Rational Type

`Rational` holds a private `i64` numerator and a private `NonZeroU64` denominator, in lowest terms. A private constructor takes a numerator and a denominator as `i128`, reduces them, fixes the sign, and narrows them, and it fails when a reduced part does not fit. A private method returns the absolute value and fails when the numerator is `i64::MIN`. The type has no arithmetic operator and no `Ord`.

The type is written in the crate, because a type from `num-rational` in the public surface would make that crate a public dependency (DEP-3 of the coding standard).

### 8.2. Algorithm

The crate evaluates the defect rule of Section 6.1 of the reference over one common denominator, so it needs no rational addition. Let $h$, $c$, and $b$ be the numbers of handles, crosscaps, and boundaries, $k$ and $l$ the numbers of cone points and corners, finite or infinite, $A_i$ the finite cone orders, and $a_j$ the finite corner orders.

The finite orders are taken in one fixed sequence: the cone orders as `cone_orders()` lists them, then the corner orders of each boundary as `corner_orders()` lists them, boundary by boundary as `boundaries()` lists them. Every operation is checked and works in `i128`:

1. $L$ is the least common multiple of the finite orders, starting at 1, built one order $n$ at a time in the fixed sequence as $L \leftarrow (L / \gcd(L, n)) \cdot n$.
2. $D = 2L$.
3. The numerator is

   $$N = D\,(2 - 2h - c - b - k) - L\,l + \sum_{i} \frac{D}{A_i} + \sum_{j} \frac{L}{a_j}$$

   which is $D$ times the defect rule: a finite cone point of order $A$ has the defect $1 - 1/A$, a finite corner of order $a$ has $1/2 - 1/(2a)$, an infinite cone point has 1, and an infinite corner has $1/2$ (Section 6.1 of the reference). The crate sums the terms from left to right, in the fixed sequence.
4. The Euler characteristic is $\chi = N / D$, reduced and narrowed to `Rational`.
5. Twice the characteristic is $2\chi = N / L$, reduced and narrowed to `Rational`, because `area_over_pi` needs it.
6. The crate checks that the absolute values of the reduced $\chi$ and $2\chi$ fit `Rational`, which holds exactly when neither reduced numerator is `i64::MIN`.

### 8.3. Overflow

SIG-11. The crate MUST compute $\chi$ exactly with checked arithmetic and return `Overflow` instead of a value whenever an operation does not fit, or when the reduced $\chi$, the reduced $2\chi$, or the absolute value of either does not fit `Rational`, because a wrong $\chi$ gives a wrong geometry without any error (`DEC-25`), and a value that fits at construction leaves `area_over_pi` without a failure path.

SIG-12. The crate MUST compute the intermediate values of Section 8.2 in `i128` and narrow only the reduced results, because narrowing an intermediate value rejects signatures whose characteristic fits `Rational`.

Equivalent signatures have the same canonical features, so they run the same operations in the same order and succeed or fail together.

### 8.4. Recomputation

`Signature` does not store $\chi$, $2\chi$, the group order, or the deformation dimension, because TYPE-3 of the coding standard forbids storing a value that other fields determine. One private function recomputes them from the stored canonical features, with the computations of Sections 8.2, 9.3, and 9.5 that the constructor ran. It holds the only `expect` of the crate, in the form of ERR-6 of the coding standard, and the public accessors call it.

## 9. Classification

### 9.1. Methods

SIG-13. Each classification method MUST return the value that this section defines, and MUST return `None` where it defines no value, because a value for a case that no source covers would present an invented number as a fact.

| Method | Definition | Source |
| --- | --- | --- |
| `euler_characteristic()` | $\chi$ by the defect rule (Section 8) | Section 6.1 of the reference |
| `geometry()` | `Spherical` when $\chi > 0$, `Euclidean` when $\chi = 0$, and `Hyperbolic` when $\chi < 0$ | Section 7.1 of the reference. For a signature with an infinite order, `DEC-10` and `UNV-21` |
| `is_compact()` | No order is infinite | Section 7.1 of the reference |
| `is_frieze()` | Some order is infinite and $\chi = 0$ | Sections 2.2, 7.1, and 8.3 of the reference |
| `is_general_non_compact()` | Section 9.2 | Section 2.1 of the architecture, `DEC-19` |
| `group_order()` | $2/\chi$ when spherical, else `None` (Section 9.3) | Section 7.3 of the reference |
| `area_over_pi()` | The area divided by $\pi$, $2\lvert\chi\rvert$ when spherical or hyperbolic, else `None` (Section 9.4) | Section 7.3 of the reference |
| `deformation_dimension()` | Section 9.5, for a compact hyperbolic signature only, else `None` | Section 10.1 of the reference, and item 15 of Section 12 of the reference for the restriction to compact signatures |

### 9.2. General Non-Compact Signatures

Section 2.1 of the architecture defines the term. `is_general_non_compact()` returns true exactly when all of these hold:

- Some order is infinite.
- $\chi < 0$, which excludes the 7 friezes, whose $\chi$ is 0.
- The signature is not a triangle group with ideal corners, which is the form `*pqr`: no handle, no crosscap, no cone point, and exactly one boundary with exactly three corners.
- The signature is not a rotation subgroup of such a group, which is the form `pqr`: no handle, no crosscap, no boundary, and exactly three cone points.

A corner or cone point of infinite order counts toward the three, so `*(inf)(inf)(inf)` is not a general non-compact signature, while `3*(inf)` and `(inf)(inf)(inf)(inf)` are.

### 9.3. Group Order

`group_order()` returns $2/\chi$, which Section 7.3 of the reference states is the group order. The constructor computes it for every spherical signature from the reduced $\chi$ as twice its denominator divided by its numerator, in checked `i128` arithmetic, and returns `Overflow` when the division leaves a remainder or the quotient does not fit `NonZeroU64`. So the method has no failure path and returns `None` only for a signature that is not spherical. The result is 64 bits wide because `*22n` has the order $4n$ (Section 8.2 of the reference).

### 9.4. Area

`area_over_pi()` returns $2\lvert\chi\rvert$ for every spherical and every hyperbolic signature, including a non-compact hyperbolic one. Section 7.3 of the reference states the formula without recording whether it covers a non-compact orbifold, so that value rests on `UNV-21`. Section 15.3 raises this with the owner. The method has no failure path, because of step 6 of Section 8.2.

### 9.5. Deformation Dimension

For a compact hyperbolic signature, `deformation_dimension()` returns the dimension of the Teichmuller space of [TH], Corollary 13.3.7 (Section 10.1 of the reference), with $k$ cone points and $l$ corners:

$$\dim T(O) = -3\chi(X_O) + 2k + l = -6 + 6h + 3c + 3b + 2k + l$$

The second form reads $\chi(X_O)$ as $2 - 2h - c - b$ (Section 15.1). The method returns `None` for a Euclidean signature, because the counts of Section 10.2 of the reference are open (`UNV-10`), and for a non-compact signature (`UNV-21`).

The constructor computes the dimension with checked arithmetic, after the checks of Section 6, and returns `Overflow` when the value does not fit `u32`, which includes a negative value. So the method has no failure path.

## 10. Errors

### 10.1. Structure

SIG-14. The crate MUST implement `Error` as ERR-1 of the coding standard requires, as an opaque struct that carries the operation that failed, with `kind()` returning a `Copy`, `#[non_exhaustive]` `ErrorKind`, because callers match on the kind, never on the text.

`Error` has these private fields:

- `operation`: A `&'static str`, which is `"parse orbifold signature"` for every error of this crate.
- `detail`: A private enum with one variant for each cause, which carries the data that the text of Section 10.2 shows.
- `span`: The `core::ops::Range<usize>` of Section 5.

`kind()` computes the kind from `detail` with a `match` that has no wildcard arm (TYPE-3 and TYPE-7 of the coding standard). No error of this crate has a cause, so `source()` returns `None`. The error stores no part of the input text beyond the one character or order that its text shows, because echoing untrusted text is a decision for the caller.

### 10.2. Kinds and Text

SIG-15. `Display` for `Error` MUST be `cannot parse orbifold signature: ` followed by the text of the detail in this table, because `escher-cli` prints it as the diagnostic and its snapshots fix it.

| Kind | Detail carries | Text after the prefix |
| --- | --- | --- |
| `Empty` | Nothing | `the signature is empty` |
| `UnexpectedCharacter` | The character | `unexpected character 'q'`, with the character in Rust debug form, so a control character is escaped |
| `UnclosedParenthesis` | Nothing | `unclosed parenthesis` |
| `ZeroOrder` | Nothing | `order 0 is not allowed` |
| `MultiDigitOrder` | Nothing | `a digit 1 followed by another digit is ambiguous, write an order of 10 or more in parentheses, such as (12)` |
| `AmbiguousOrder` | The order | `order 3 after a boundary and a handle or crosscap is ambiguous`, with the bare value for an order of 10 or more, such as `order 12 after ...` and not `(12)`, and with `inf` for an infinite order |
| `LimitExceeded` | Which limit | `the signature is longer than 1024 bytes`, `order is larger than 4294967295`, or `the signature has more than 64 features` |
| `BadOrbifold` | Nothing | `bad orbifold, no symmetry group has this signature` |
| `PositiveNonCompact` | Nothing | `an infinite order needs an Euler characteristic of 0 or less` |
| `Overflow` | Which value | `the Euler characteristic does not fit exact 64-bit arithmetic`, `the group order is not a whole number or does not fit a 64-bit unsigned integer`, or `the deformation dimension does not fit a 32-bit unsigned integer` |

## 12. Testing

### 12.1. Tests

The tests form these layers:

| Layer | Oracle | What it catches |
| --- | --- | --- |
| Table tests | The Euclidean, spherical, and frieze tables, the bad families, and the printed values of the reference | A wrong characteristic, classification, group order, area, or dimension |
| Exhaustive enumeration | The 17 Euclidean signatures of Section 8.1 of the reference, and a test-side model that applies rules 1 to 5 in both directions and groups the signatures within a bound into classes | A lost or extra Euclidean signature, two canonical strings for one class, and one string for two classes |
| Property tests | The same rules applied at random, the round trip, and the formula of Section 9.5 | A form that depends on the spelling, a panic, a span off a character boundary, and a negative deformation dimension |
| Unit tests | The kinds, spans, and texts of Sections 5 and 10.2, and the arithmetic of Sections 8 and 9 | A wrong error, and a missed overflow |

The snapshots of the error texts live in `escher-cli`, so this crate has no `insta` dependency. No known input produces the `Overflow` of the group order or of the deformation dimension, so unit tests check their texts and failure paths on the private functions.

## 13. Dependencies

SIG-17. The crate MUST declare `thiserror` as its only normal dependency, because each further dependency adds build time, licence obligations, and supply-chain risk (DEP-2 of the coding standard). It MUST expose no type of a dependency in its public surface, because such a type makes the dependency a public dependency whose upgrade breaks the crate (ERR-2 and DEP-3).

The only dev-dependencies are `proptest`, with `default-features = false` and the feature `std`, and `escher-reference`. The crate declares no Cargo feature.

## 14. Unverified Statements

PLAN-3 of the plan requires this list. Each row names an unverified statement of Section 7 of the plan that the code relies on, the sections of this document that rely on it, and what the code does about it:

| Label | What the code relies on | Relied on in | What the code does |
| --- | --- | --- | --- |
| `UNV-20` | The canonical string, parentheses for orders of 10 or more, the spellings `(inf)` and U+221E for an infinite order, and `1` on its own as the trivial signature | 4, 7, 7.4 | Implements them as project conventions. The tests check their internal consistency, because no source exists to compare them with |
| `UNV-21` | The geometry of a signature with an infinite order and $\chi \neq 0$ | 6, 9.1, 9.4, 9.5 | Classifies it by the sign of $\chi$ when $\chi < 0$ (`DEC-10`), rejects it when $\chi > 0$ (Section 6), returns its area (Section 9.4), and returns no deformation dimension (Section 9.5) |
| `UNV-10` | The deformation counts of Euclidean signatures | 9.5 | Avoids them. `deformation_dimension()` returns `None` for a Euclidean signature |

## 15. Assumptions and Points for the Owner

### 15.1. Assumptions

These readings of this design rest on no sentence of a source. Each names what would settle it:

- Rules 1 to 4 apply to an infinite order as they apply to a finite one, and the completeness of the rules that [CBG] states covers signatures with an infinite order. The canonical form and its separating property rely on this. A source that states the rules for non-compact signatures would settle it (`UNV-20`, `UNV-21`).
- $\chi(X_O) = 2 - 2h - c - b$ in Corollary 13.3.7 of [TH]. This is the part of the defect rule of Section 6.1 of the reference that comes from `o`, `x`, and `*`, set against formula 13.3.4 of [TH] in Section 6.2 of the reference. No sentence of the reference states it in one line. A source that states the Euler characteristic of the underlying surface in these terms would settle it.
- The deformation dimension $-6 + 6h + 3c + 3b + 2k + l$ is never negative for a compact hyperbolic signature. No cited source states it. The constructor rejects a negative value with `Overflow` (Section 9.5), and a property test checks that no generated signature meets that rejection. A source that states the dimension as non-negative for every compact hyperbolic orbifold would settle it.

### 15.3. Points for the Owner

None of these blocks the crate. Each states what the design does until the owner decides:

1. Order of the infinite order. The design sorts it above every finite order, which gives `*(inf)22` and `(inf)22` and follows the advice of [CBG] and its `*∞32`. Sorting it below would give `*22(inf)` and `22(inf)`, which matches the frieze table as printed. Section 7.1 names what a later change alters.
2. Rejection of unparenthesized multi-digit orders. The design rejects a `1` directly followed by a digit, so `11` and `*11` are rejected although `DEC-8` accepts an order of 1 and [CBG] and [CH] write them. This is the sounder option, because the other reading of such a text names a different group.
3. Area of a non-compact hyperbolic signature. The design returns it under `UNV-21` (Section 9.4). The stricter option returns it for compact signatures only, until the reference cites a source for the non-compact case.

## 16. Security Considerations

The text comes from an untrusted party, who can choose any `&str`.

SIG-18. The crate MUST enforce the limits of this table and return `LimitExceeded` when an input exceeds one, because without a limit a crafted signature makes this crate and every later crate spend unbounded memory and time.

| Limit | Value | Reason for the number |
| --- | --- | --- |
| Length of the text | 1024 bytes, checked before the scan | It exceeds the 768 bytes of the longest canonical string, so every canonical string parses. The number is a choice of this design |
| Order | `u32::MAX`, 4294967295 | `DEC-25`. No operation of this crate costs more for a larger order. Later crates set their own limits for costs that grow with the order |
| Size | 64, with a handle counted twice | It bounds the quadratic canonicalization and the size of the input to later crates. A handle counts twice so that rule 5 does not change the size. The number is a choice of this design |

Two residual risks remain. An order of 20 or more written without parentheses, such as `23` meant as one order, names a different group without an error (Section 4.2). A classification of a non-compact signature rests on `UNV-21` and can turn out to be wrong.

## 18. References

### 18.1. Normative References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC5234] Crocker, D., Ed. and P. Overell, "Augmented BNF for Syntax Specifications: ABNF", STD 68, RFC 5234, January 2008, <https://www.rfc-editor.org/info/rfc5234>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.

### 18.2. Informative References

The tags [CBG], [CH], and [TH] resolve to Section 13.1 of `docs/research/orbifold-notation.md`.
