# Avoiding Claudelish

| Field | Value |
| --- | --- |
| Status | Living document |
| Date | 2026-12-22 |
| Applies to | Every Markdown document and all API documentation in this repository |

## 1. Scope

This guide sets the rules that keep Claudelish, the recognizable prose habits of large language models (LLMs), out of this repository. It adds to the writing guide, which prevails where the two disagree. A reader who meets these habits stops trusting the text, and then skims it or rechecks its facts.

The guide judges the text and never its author. A reviewer reports the phrase and its rewrite and does not guess at authorship.

## 2. Requirements Language

### 2.1. Key Words

Best Current Practice (BCP) 14 defines the key words in this section.

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.2. Terminology

This guide uses the terms of Section 2.2 of the writing guide, such as author and reviewer, and adds these:

- Claudelish: Prose whose recurring habits of vocabulary, sentence construction, structure, formatting, or tone mark it as unedited output of an LLM.
- tell: One such habit, such as a marker word or a list item that opens with a bold label.
- cluster: Two or more tells in one paragraph. A cluster is a stronger sign than a single tell [WIKI-AI].
- actor: The grammatical subject that performs the action of the verb of a sentence.
- phrase list: The fixed phrases and patterns of Section 6, which mark tells that a text search finds.
- writing guide: The document `docs/writing-documentation.md`.

## 3. Catalogue of Tells

Each subsection states its rules and then gives a table of tells. Every example is an illustration, and its rewrite shows the plain form. The design documents, and not a rewrite here, are the record of the behaviour of the crates.

Every rule of this section is a judgement rule. For some of them a reviewer can search the text for the entries of the phrase list (Section 6).

### 3.1. Vocabulary

CLD-1. An author MUST NOT use the marker words, promotional adjectives, or substitutes for "is" and "has" that the phrase list of Section 6.2 holds. They carry no fact, and a reader who meets them reads the sentence around them as filler. The author writes the concrete thing with a plain verb such as "is", "has", "runs", "builds", or "returns".

CLD-2. An author MUST write out in plain words the relation that agent shorthand compresses, such as `gated on`, `load-bearing`, or `byte-identical`, and name both sides of it, because a reader who does not share the shorthand has to guess the relation.

| Tell | Example | Rewrite |
| --- | --- | --- |
| Marker words | `This section delves into the intricate landscape of hyperbolic tilings.` | This section describes how `escher-domain` builds the fundamental domain of a hyperbolic reflection triangle. |
| Promotional adjectives | `escher offers a powerful, seamless, and blazing fast way to render tilings.` | `escher render` writes the tiling of a signature to a PNG file, and the bytes of the file do not depend on the number of threads. |
| A substitute for "is" or "has" | `escher-signature serves as the single source of truth for the canonical form.` | `escher-signature` parses a signature and prints its canonical form. |
| Claudish shorthand | `The merge is gated on CI.` | The agent runs `just merge` only after the CI run of the last commit of the branch concluded `success` with every job succeeded. |
| Claudish shorthand | `This check is load-bearing.` | Without `check-workflow-pins`, nothing reports an action that a workflow does not pin to a full commit SHA. |
| Claudish shorthand | `The two PNG files are byte-identical.` | `cmp` reports no difference between the two PNG files. |
| Filler | `It is worth noting that escher simply writes a PNG file.` | `escher render` writes a PNG file. |

### 3.2. Sentence Constructions

CLD-3. An author MUST make the actor of each sentence a person, a program, or a component that performs the action, such as the user, the command `escher render`, Cargo, or the crate `escher-domain`. An abstract thing that lies, promises, or refuses, such as a check that "will not lie to you", hides which component acts and what it does.

CLD-4. An author MUST NOT frame a claim as the denial of a claim that nobody made, as in `it is not X, it is Y` or `not only X but also Y`, because the denied claim plants an idea the reader did not hold, and the reader then has to work out which of the two the document asserts. A contrast is allowed where the reader is likely to hold the wrong view, such as the belief that `escher render` draws every signature that `escher info` accepts.

CLD-5. An author MUST NOT append a participle phrase that comments on a sentence, such as `, highlighting its focus on safety`, because such a phrase asserts significance with no fact behind it, and a reader cannot check it. The author states a consequence or a reason as a clause of its own, joined with "so" or "because".

CLD-6. An author MUST list exactly the items that exist, because a list padded to three items for rhythm adds a claim that nothing backs, and a list cut to three drops a real item.

CLD-7. An author MUST state what is untested or unknown plainly, and what is known with its source or the condition under which it holds. A hedge such as `based on available information` or `could potentially` leaves the reader unable to tell a tested fact from a guess.

| Tell | Example | Rewrite |
| --- | --- | --- |
| Abstract thing as actor | `The verification will not lie to you about a broken domain.` | `escher info --check` prints one line for each check of the verification and gives exit status 1 when a check fails. |
| Denial pivot | `escher render is not a vector renderer, it's a raster renderer.` | `escher render` computes the colour of each pixel from samples. Escher has no vector output. |
| Trailing "-ing" analysis | `escher render writes the file only after rendering succeeds, highlighting its focus on safety.` | `escher render` writes the file only after rendering and encoding succeed, so a failed render leaves an existing file as it was. |
| Reflexive rule of three | `The renderer is fast, accurate, and elegant.` | `docs/design/render.md` states the accuracy of `escher-render`, measured against high-precision reference arithmetic. |
| Hedge | `Based on available information, higher corner orders could potentially work.` | `escher-domain` refuses a corner order above its limit with the error kind `LimitExceeded`. |

### 3.3. Paragraph and Document Structure

CLD-8. An author MUST open each document, section, and paragraph with its content and MUST end it when the content ends. An opening that announces what follows adds reading time and no fact, and a closing sentence that restates the paragraph is a second statement that can diverge from the first (Section 4.5 of the writing guide).

CLD-9. An author MUST NOT add a closing section of challenges or outlook, and MUST record limits and open questions where the document type puts them, such as the open questions of a design document. A generic closing section holds no requirement and no decision, so an agent cannot act on it.

| Tell | Example | Rewrite |
| --- | --- | --- |
| Signposting | `Let's dive into how the fold works.` | `escher-render` folds each sample into the fundamental domain before it chooses the colour of the sample. |
| Restating summary | A paragraph about the thread pool of `escher render` that ends `In short, the thread pool keeps renders fast.` | Delete the last sentence. |
| Formulaic closing section | `## Challenges and Future Outlook`, or `Despite these challenges, the tool is ready.` | An open question in the design document, with what decides it. |
| Overlong introduction | A README that opens with three paragraphs on why symmetry matters | The README opens with what the project is, as RDM-6 of `docs/writing-readmes.md` requires. |

### 3.4. Formatting

CLD-10. An author MUST NOT open an unordered list item with a label in bold. The item is a complete sentence or a `term: definition` entry, as Section 2.2 of the writing guide shows. A bold label repeats the first words of the item, and a reader who skims the labels skips the sentences that hold the facts.

CLD-11. An author SHOULD use bold only for a warning that the reader must not miss, and SHOULD add a heading only over content that a reader would cite on its own. Bold on many phrases hides the one that matters, and a heading over each short paragraph splits one point into fragments that lack context.

| Tell | Example | Rewrite |
| --- | --- | --- |
| Bold-label bullet | `- **Fast:** renders on a thread pool of its own.` | `escher render` renders on a thread pool of its own. |
| Too much bold | `The **hyperbolic** tiling renders in the **Poincare disk**.` | A hyperbolic tiling renders in the Poincare disk. |
| A heading on everything | A section with a level-three heading over each one-sentence paragraph | One section with its paragraphs in order |
| Leftovers of a chat interface | `contentReference[oaicite:1]`, or a link that ends in `utm_source=chatgpt.com` | Delete the marker, and cite the source by its plain address. |

### 3.5. Tone

CLD-12. An author MUST address the reader of the document in the neutral register of a specification and MUST NOT write to the person who asked for the text. Praise, agreement, offers of more help, and apologies are leftovers of the chat in which the text was written, and they tell the reader that nobody edited it.

CLD-13. An author MUST state the significance of a change or an item as what a user or an agent can do with it, because an inflated claim of importance gives the reader nothing to check and hides the fact that matters.

| Tell | Example | Rewrite |
| --- | --- | --- |
| Sycophantic opener | `Great question! The tool draws the valid colouring with 2 colours by default.` | `escher render` draws the valid colouring with 2 colours when the domain has one, and one colour otherwise. |
| Chat leftover | `I hope this helps! Let me know if you would like more examples.` | Delete the sentences. |
| Apology | `Apologies for the confusion in the earlier section.` | Correct the earlier section. |
| Inflated significance | `This change is a pivotal milestone for symmetry-based art.` | After this change, `escher render` draws each of the 17 Euclidean signatures. |

### 3.6. Content and Truthfulness

CLD-14. An author MUST give a checkable source for each claim. A claim about the world outside the repository cites a named source. A claim about the repository names the file, the recipe, the measurement, or the section that records it. Vague attribution such as `experts agree` and an unverifiable superlative give the reader nothing to check, and an agent that repeats them spreads an unsupported claim.

CLD-15. An author MUST check every identifier, command, path, option, version, number, and citation in a draft against the code or the source before the draft is done, and MUST delete what the author cannot check. A plausible name that does not exist becomes a defect when an agent copies it (Section 6.3 of the writing guide).

| Tell | Example | Rewrite |
| --- | --- | --- |
| Vague attribution | `It is widely known that coset enumeration can run forever.` | `enumerate` of `escher-group` stops at the limit of its `CosetLimit` and returns an error that claims nothing about the index, as `docs/design/group.md` records. |
| Unverifiable superlative | `escher is the most complete orbifold renderer.` | `escher render` draws a signature only when `escher-domain` builds its fundamental domain, and `docs/design/domain.md` lists those signatures. |
| Invented option | `Set ESCHER_THREADS=8 to change the number of threads.` | `escher` reads no environment variable of its own. The option `--threads` of `escher render` sets the number of threads. |
| Self-certification | `Every entry in this list is verified and accurate.` | Each entry names the signature, the command, and the observed output. |
| Invented citation or link | A reference to an RFC number or a page that does not exist | A reference whose address the author opened |

## 4. Tells That the Writing Guide Already Rules

The writing guide has the rule for each of these tells:

| Tell | Section of the writing guide |
| --- | --- |
| Em dashes, en dashes, curly quotes, emoji, and semicolons in prose | 8, checked by `check-prose` |
| Long paragraphs, a list for an argument, or a run of short bullets | 4.1 |
| Status and diary lines in a design document | 3.6 |
| Project history in code and API documentation | 7.1 |
| Metaphor and idiom | 6.4 |
| A second name for one concept | 4.4 |
| The same fact stated twice | 4.5 |
| "see above" and "as mentioned" | 6.1 |

Wikipedia lists headings in title case as a tell [WIKI-AI]. Section 8 of the writing guide requires title case, so a reviewer does not report it.

## 5. Strength of the Evidence

This section is non-normative. A single tell is weak evidence of who wrote a text, and only a dense cluster is a strong sign [WIKI-AI]. This guide bans the listed words because they carry no content, and a reviewer never cites one as evidence of authorship.

## 6. The Phrase List

This section lists the fixed phrases and patterns of the tells that a text search finds. No configured tool checks them yet, so they are judgement rules, and a reviewer searches each changed file for them. The list covers only part of the rules of Section 3, and the reviewer judges the rest without a list.

### 6.1. Scope

The phrase list applies to the text that `check-prose` reads under Section 8 of the writing guide. An entry matches as follows:

- It matches in any case.
- A fixed phrase matches only as whole words. A hyphen joins the words of a phrase, so `byte-identical` is one phrase, and `gated on` does not match inside `investigated on`.
- A phrase that a line break splits still matches.
- The list does not apply to an entry of a References section, because the title of a cited work keeps its own words.

A document that names the phrases, such as this guide, puts each of them in a code span or a fenced code block.

### 6.2. Fixed Phrases

This table holds the fixed phrases by tell, with the form to write instead. An author adds a phrase to the row of its group.

| Group | Section | Phrases | Write instead |
| --- | --- | --- | --- |
| Marker words | 3.1 | `delve`, `delves`, `delved`, `delving`, `tapestry`, `testament`, `pivotal`, `crucial`, `crucially`, `showcase`, `showcases`, `showcased`, `showcasing`, `meticulous`, `meticulously`, `commendable`, `intricate`, `intricacies`, `realm`, `landscape` | The concrete thing |
| Promotional adjectives | 3.1 | `seamless`, `seamlessly`, `robust`, `robustly`, `robustness`, `powerful`, `groundbreaking`, `vibrant`, `breathtaking`, `nestled`, `blazing fast`, `blazingly fast` | The measurable property |
| Substitutes for "is" and "has" | 3.1 | `serves as`, `stands as`, `boasts`, `boast` | The plain verb |
| Claudish shorthand | 3.1 | `load-bearing`, `byte-identical`, `gated on`, `gated behind` | The relation in plain words, with both of its sides |
| Filler | 3.1 | `it's worth noting`, `it is worth noting`, `worth mentioning`, `it's important to note`, `it is important to note`, `needless to say`, `simply` | The fact, with the filler deleted |
| Hedges | 3.2 | `based on available information`, `while specific details are limited`, `as of my last update`, `as of my knowledge cutoff`, `could potentially`, `may potentially`, `might potentially` | What is known with its source, or a plain statement of what is untested or unknown |
| Signposting | 3.3 | `let's`, `let us`, `dive into`, `deep dive`, `here's` | The content itself |
| Formulaic closings | 3.3 | `despite these challenges`, `future outlook` | Limits and open questions where the document type puts them |
| Chat leftovers and flattery | 3.5 | `great question`, `you're absolutely right`, `you are absolutely right`, `i hope this helps`, `let me know`, `would you like`, `feel free to`, `happy to help`, `apologies for` | Text addressed to the reader of the document |
| Vague attribution | 3.6 | `experts agree`, `experts argue`, `experts say`, `experts believe`, `industry reports`, `observers have cited`, `it is widely known`, `it is widely believed`, `studies show` | A source that the reader can check |
| Leftovers of a chat interface | 3.4 | `oaicite`, `contentreference`, `utm_source=chatgpt.com` | Nothing, with the source cited by its plain address |

### 6.3. Patterns

These six patterns complete the fixed phrases. The first five apply to the text of a paragraph, with its line breaks read as spaces, and the sixth applies to each line:

| Pattern | Matches | Rule |
| --- | --- | --- |
| First | A comma followed by `highlighting`, `underscoring`, `emphasizing`, `fostering`, `reinforcing`, `solidifying`, or `cementing` | CLD-5 |
| Second | `in conclusion`, `in summary`, `in short`, `to summarize`, `to sum up`, or `overall`, followed by a comma, at the start of a paragraph or a sentence | CLD-8 |
| Third | `not only` followed by `but also` with no full stop, question mark, or exclamation mark between them | CLD-4 |
| Fourth | `it is not` or `it's not` followed, with no full stop, question mark, or exclamation mark between them, by a comma and `it is` or `it's` | CLD-4 |
| Fifth | `certainly`, `of course`, `absolutely`, or `sure`, followed directly by an exclamation mark | CLD-12 |
| Sixth | A line that opens an unordered list item with `-`, `*`, or `+` followed by text in bold | CLD-10 |

### 6.4. False Positives

This table lists where a false positive is likely and how an author resolves it, and it names the words that stay off the list on purpose. The tell of a word off the list stays a judgement rule.

| Phrase or pattern | Likely false positive | Resolution |
| --- | --- | --- |
| `robust`, `robustness` | The technical term for Postel's principle of tolerant input | Name the behaviour, such as "accepts malformed input". |
| `serves as` | The sense "is used as", as in the double of a reflection domain that is used as a rotation domain | Write "is used as" or "is". |
| `landscape` | The orientation of an image | Name the size, such as "wider than it is tall". |
| `crucial`, `pivotal`, `testament`, `realm` | A quotation of a source | Paraphrase the quotation. |
| Fourth pattern | A sentence that corrects a view the reader is likely to hold | State the fact in two sentences, as the rewrite of the pivot in Section 3.2 does. |
| `underscore`, `underscores` | The character `_` in identifiers | Off the list. |
| `just` | The task runner | Off the list. |
| `easy`, `easily`, `rich` | Ordinary uses | Off the list. |
| `reflecting` | Reflections in mirrors, a subject of this repository | Off the list of participles. |

## 7. Revision Procedure

An author runs these steps on a draft before handing it to review, and a reviewer runs steps 2 to 10 again on every draft that it reviews. Step 1 is a tool check, and the other steps are judgement.

1. Run `just check-prose` on each changed file and fix every finding.
2. Search each changed file for the phrases of Section 6.2 and the patterns of Section 6.3, and rewrite each hit that is not a false positive of Section 6.4.
3. Read the first sentence of the document and of each section, and delete each one that announces, praises, or restates the title (CLD-8).
4. Read the last sentence of each paragraph, and delete it when it restates the paragraph (CLD-8).
5. Find the actor of each sentence, and replace each abstract actor with the component that acts (CLD-3).
6. For each adjective of quality or size, write the measurement or the property that it stands for, or delete it (CLD-1, CLD-13).
7. Count the items of each list and of each series in a sentence, and keep only the items that exist (CLD-6).
8. Check every identifier, command, path, option, version, number, and citation, and delete what cannot be checked (CLD-15).
9. Rewrite each list item that opens with a bold label (CLD-10).
10. Where a paragraph still holds a cluster, rewrite it from its facts instead of swapping single words, because a synonym in the same sentence keeps the shape of the tell.

## 8. References

- [RFC2119] Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997, <https://www.rfc-editor.org/info/rfc2119>.
- [RFC8174] Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017, <https://www.rfc-editor.org/info/rfc8174>.
- [WIKI-AI] Wikipedia, "Wikipedia:Signs of AI writing", read 2026-11-17, <https://en.wikipedia.org/wiki/Wikipedia:Signs_of_AI_writing>.
