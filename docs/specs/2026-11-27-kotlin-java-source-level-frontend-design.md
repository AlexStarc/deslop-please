# Design: a source-level front end for Kotlin and Java

Status: approved in discussion on 2026-11-27 and revised after a spec review on 2026-11-28. Stages 0–1 are complete for Kotlin and Java. Kotlin declarations, typed receivers, and the `tangle` and `shallow-module` fixtures are implemented in stage 2 ([measurements](../measurements/2026-11-29-stage-2.md)). Access and receiver inference for `field-leak`, Java parity, and user documentation remain.

## Goal

`deslop-please` reports `module-cycle`, `shallow-module` and `field-leak` on Kotlin and Java code without building it. `wide-directory` and `long-file` follow from the file layout; `tangle` follows once references resolve.

Kotlin comes first. It is about 96% of the files the front end is built against.

## Why source-level

Two ways to index JVM code were considered.

- A compiler-based front end through [scip-java](https://github.com/scip-code/scip-java). It is accurate, but it indexes only through a Gradle or Maven build, it recompiles the project on each run, and its fix for Android projects on AGP 9 was merged on 2026-11-19 and is in no release. It cannot read a `ya.make` tree.
- A source-level front end on tree-sitter. It reads any tree of `.kt` and `.java` files in seconds, with no JDK, Gradle or build. It resolves names by heuristics, so it reports less than a compiler would and it can be wrong.

The second is chosen because the code it is built against is a 33.5k-file Android build and a `ya.make` tree, and because the linter is meant to run inside agent loops. The price is precision, so the success criteria measure it on real code.

## Success criteria

Measured on a private Android code base, the yardstick: seven Gradle modules, 782 files, 193 of them in `main`.

1. A cold run, with no cached index, over `main` of all seven modules ends without a panic and takes under 5 seconds.
2. At least 99% of the Kotlin files parse with no tree-sitter error node. The others are listed.
3. Every `module-cycle` finding is true when checked against the imports and the uses. All of them are checked; the author of the code spot-checks.
4. Of 30 `field-leak` findings checked by hand, at least 24 are true.
5. Kotlin and Java versions of the six fixture families the port also wrote in Python and TypeScript report the same keys as the Rust fixtures. The families are `module_cycle`, `tangle`, `field_leak`, `shallow`, `small_types` and `clean`.
6. `docs/languages.md` describes Kotlin and Java, and the README's tables have their rows.

The yardstick's numbers are written down in this repository; its code and its path are not.

## Architecture

### What stays

The lints (`src/lint`), the graph (`src/graph`) and the report (`src/format`) are used as they are. The model builder for indexed languages (`src/model/from_scip`) is kept and changes in these places:

- It gains a `Syntax::Kotlin` and a `Syntax::Java`, which tell it how the two languages write what it reads from a file's text: comments, strings, imports, assignment, declared types.
- The syntax is chosen per document, from the language name the index gives the document. The decoder reads that name, which it skips now.
- A field counts as a scalar also when its written type is a value type of the project, as described under "What the lints read".
- `mark_methods` decides for the two languages from a symbol's kind: a constructor or a static method takes no instance, and any other method of a class takes one.
- Two of its rules are stated for the two languages. A package loses a first part equal to the module's name, as Python's does. A package is never test code by its name; test code is what the test source sets hold.

### What is new

A front end under `src/languages/tree/` that turns source files into a SCIP index, the format the port already reads from `scip-python` and `scip-typescript`.

| Part | Does |
| --- | --- |
| `kotlin.rs`, `java.rs` | Hold the grammars and walk each file: the declarations, the imports, and every name the code writes outside `import` and `package` lines. |
| `table.rs` | The symbol table: every type, member and top-level function declared in the build, by fully qualified name, with what each type extends and which types are value types. |
| `resolve.rs` | Maps each name to one symbol, or to nothing. |
| `scip.rs` | Writes the SCIP messages the port's decoder reads: the index, its documents, their occurrences and symbol information. |

No external program runs for these languages. Nothing is downloaded.

### Data flow

```
detect.rs      which Gradle modules are here, and which of their files the run checks
     |
tree/          parse every file  ->  declarations  ->  symbol table of the whole build
               ->  resolve each use  ->  one SCIP index for the run (bytes)
     |
scip::read     the port's decoder, as for scip-python's output
     |
from_scip      one model per Gradle module, as for one Python package
     |
lint, format   unchanged
```

The symbol table covers the whole build, so a class declared in another module can be followed to tell a receiver's type. Only references to items declared in the module being checked enter its model: a symbol's package is the module that declares it, and `from_scip` leaves out what is not in the project's package, as it does for Python's standard library.

The index is cached like the Python one, under `$XDG_CACHE_HOME/deslop-please/` (else `~/.cache/deslop-please/`), one directory per build and source-set selection. Its stamp holds a front-end version and every source file's hash. The front-end version is a constant of its own, raised whenever the resolver or a grammar changes, so that a changed front end never reads an old index.

### Symbols

One scheme for both languages, in the descriptors the decoder already parses:

```
deslop-jvm kotlin shop/api `com.example.runqueue.queue`/
deslop-jvm kotlin shop/api `com.example.runqueue.queue`/RunQueue#items.
deslop-jvm kotlin shop/api `com.example.runqueue.queue`/RunQueue#push().
deslop-jvm kotlin shop/api `com.example.runqueue.queue`/`push`().
```

- The package field is the name of the Gradle module that declares the item, as defined under "Projects and source sets".
- The first descriptor is the package. Its parts, split at the dots, are the module's path below the module's root.
- A type is a type descriptor (`#`), a field or a property a term (`.`), a function or a method a method descriptor (`(`, `)`). A constructor is written `<constructor>`, as scip-typescript writes it.
- Each document starts with a definition occurrence for its package, as a `scip-python` document does, and carries its language name, `kotlin` or `java`.
- Positions count columns in UTF-16 code units, as the language servers behind the other indexers do, and not in bytes as tree-sitter does.
- Every definition of a type or a function carries an enclosing range, the whole item with its body. `from_scip` finds what a function's body holds through it.

Every symbol is written once with one of `scip.proto`'s symbol kinds. There is one numbering, the one `from_scip` reads already:

| Kind | Number | For |
| --- | --- | --- |
| `Class` | 7 | A class, interface, `object` or annotation class. |
| `Enum` | 11 | An `enum class`, and a Java `enum`. |
| `EnumMember` | 12 | An entry of an enum. |
| `Struct` | 49 | A record, and a data class that is a value type. |
| `Method` | 26 | A method. |
| `Constructor` | 9 | A constructor. |
| `Function` | 17 | A top-level function, and a property that holds a function. |
| `Field` | 15 | A field, and a property, also a property of an `object`. |
| `Constant` | 8 | A top-level constant. |
| `StaticMethod` | 80 | A static method, and a method of an `object` or of a `companion object`. |

`StaticMethod` goes to methods only. Given to a property, it would turn the property into a function in `from_scip`, and a reach into it would never be reported. An enum entry is an `EnumMember` and never a `Field`: as a field, a read such as `order.state == State.IDLE` would be reported as a leak of `State::IDLE`.

### Resolution

A reference is written only when one symbol of the build fits the name. Otherwise nothing is written for it. Reporting less is accepted; a wrong reference is a defect.

Candidates are gathered from every scope that can hold the name: the class's own members, the explicit imports, the names of the same package, the star imports, and Kotlin's default imports. It is not shadowing: an explicit import does not silence a same-package name. A name resolves when exactly one symbol is among the candidates. Two, for example a star import and a same-package name, leave it unresolved. Overloads share one symbol: `push().` stands for every `push` of the class.

Resolved in this version:

- A name whose type is written: parameters, properties, fields, return types, `catch` clauses, type arguments.
- `this`, and a bare name inside the class that declares it.
- `expression.member` and `expression.method()` when the expression has a known type and the member is declared there, or in a supertype declared in the build.
- Names brought by imports: plain, aliased with `as`, and star imports; and names of the same package.
- A constructor call, `Type(...)`.
- A local variable or a property without a written type, when its first value is a constructor call or a member of a typed expression.
- Members inside the lambda of `apply`, `run`, `with`, `let`, `also` and `forEach`, when the receiver has a known type.

Not resolved, and reported as such:

- Anything whose type needs inference beyond the cases above.
- Extension functions, property delegates, operators, and callable references (`::name`).
- A property with a custom getter or setter, seen from outside its class. Its getter may compute a value, so reading it proves nothing about the field.
- A `private` member, seen from outside its class.
- Generated code and everything under `build/`.

### Projects and source sets

- A **project** is a Gradle module: a directory with `build.gradle` or `build.gradle.kts`. Each is checked on its own, as each Python or TypeScript package of a monorepo is. A field leaked from one module into another is not seen in this version.
- A module's **name** is the path of its directory from the run's start directory, so two modules both called `ui` stay apart. When the module is the start directory itself, its name is the directory's own name, as `Project::name()` falls back to it. Whitespace becomes `-`, because a SCIP symbol ends a field at a space. The name is the project's name in the report and the package field of its symbols, and it is never empty: an empty field parses as no symbol, and the run would report nothing without an error.
- **Kotlin and Java files of one module are one project and one model.** Kotlin code resolves a Java class of the same module, and the reverse, and `wide-directory` counts the module's files together. In the run's `checking` line the module is named `kotlin`, `java`, or both: `checking app (kotlin, java)`. A source set's project is `checking app + demo (kotlin, java)`, and a finding that `main` gives is reported once, whichever of the module's projects hold it.
- **Sources** are every source set's `java` and `kotlin` directories. A module is checked as one project per source set: `main` on its own, and each other source set, a product flavor's or a build type's, with `main`. Never two such source sets together, since the same class name can exist in several. `--source-set <name>`, which can be given more than once, narrows the run to the source sets named; by default all are checked, and `main` named alone gives `main` alone.
- **Test code** is what the test source sets hold: those named `test`, `androidTest`, `testFixtures`, a variant's `testDemo` and `androidTestDemo`, and those ending in `Test` or `Tests`, as Kotlin multiplatform and Gradle name them, `commonTest` and `jvmTest`. A test source set goes with the source set it is named after, or with `main` when it names none.
- **Without a manifest**, when `--language kotlin` or `--language java` is given and no Gradle module is found, the current directory is the project, with its `.kt` and `.java` files, as the port takes a folder of Python scripts asked for by name. This is how a `ya.make` tree is checked. `auto` does not do this: it finds Gradle modules only.
- **Modules** are the Gradle module, then the package, then its sub-packages, named by `package` declarations and not by directories. A file with no `package` line belongs to the module's root.
- The port's list of directories that hold no sources applies, `build` among them.

### What the lints read

| Lint | In Kotlin and Java |
| --- | --- |
| `module-cycle` | Packages whose code names each other's items in a circle. An `import` alone is no use. |
| `tangle` | Types and functions that know each other in a circle, across packages, or more than seven in one. |
| `field-leak` | Code outside a class that writes, indexes, reaches into or passes on one of its fields. Reading a scalar is no leak. |
| `shallow-module` | A package that shows more of its working functions than it hides, when the list is long. A function is shown when code outside the package uses it. |
| `wide-directory`, `long-file` | More than 15 entries in a directory, more than 2,000 lines in a file, counted as for every language. |

The lints read none of Kotlin's and Java's visibility modifiers. What the modifiers change is what the front end resolves: a `private` member is resolved only inside its own class, so code outside never shows it or leaks it.

Items: classes, interfaces, objects, enums and annotation classes are types; properties and fields are fields; methods and constructors are functions; top-level functions and constants belong to the package. Constructors, static methods and the methods of an `object` or `companion object` take no instance; the other methods of a class take one, as Rust's `new` takes none and its other methods take `self`.

A **value type** is an enum, a record, or a data class every property of which is a `val` of a scalar or of a value type. The front end finds them when it builds the symbol table and writes the `Enum` or `Struct` kind for them. `Text::declared` then returns where a field's written type stands, and `scalar_fields` reads the symbol at that position: a field whose type is a value type is a scalar. Without this rule, reading an enum-typed field such as `order.state` would be reported as reaching into it.

Scalars are primitives, boxed types, `String` and value types. `q.items` reads the property `items`. `q.items = x`, `q.items += x`, `q.items++` and `q.items[0]` write it or reach into it. `q.items.add(x)` reaches into it. `q.limit` reads a scalar when `limit` is one.

### Command line

`--language kotlin` and `--language java` both keep the Gradle modules, and `auto` finds them below the start directory as it finds the other families. A module is one project with its Kotlin and Java files together, whichever name was given. When either name finds no Gradle module, the current directory is the project. `--source-set <name>` is new: it narrows the run to the source sets named, each checked with `main`. It is an error when no Gradle module of the run has a `src/<name>` directory, and it does not apply to the other families.

## Error handling

- A file that does not parse cleanly is still indexed for what did parse. The run ends with one line on stderr saying how many files had error nodes; criterion 2 is that number.
- A name that cannot be resolved produces no occurrence and no message.
- A file that cannot be read or decoded is an error naming its path, as for the other languages, and the run stops.
- `--source-set` naming a directory that no Gradle module of the run has is an error, as an unknown language is.
- The front end does not panic on input: it unwraps nothing that comes from a parsed file.
- A project with no Kotlin or Java file in its source sets is left out, as a project with no sources is now: a module with no `main` is checked as its other source sets alone.

## Testing

- Unit tests for the symbol table, the resolver and the SCIP writer, next to the code and named as the port names them.
- Fixtures under `tests/fixtures/` for the six families, in Kotlin first and then in Java: `kt_module_cycle`, `kt_tangle`, `kt_field_leak`, `kt_shallow`, `kt_small_types`, `kt_clean`, and the six `java_` ones. As in the port, a family's base is the project with the problem, its variants under `tests/variants/` are the restructurings that remove or hide it, and the `clean` project reports nothing. `tests/languages.rs` gains, for each, the case that checks it reports the same keys as the Rust fixture.
- Each fixture is a Gradle module in a subdirectory named after the Rust crate, `runqueue/` with its `build.gradle.kts`, and its packages start with the crate's name, `runqueue.queue.ring`, so that its keys are the Rust fixture's.
- Kotlin's `getters` and `let_getters` variants use functions, `fun items() = _items`, because a property with a custom accessor is not resolved from outside its class.
- The layout test of `wide-directory` and `long-file` runs on `kt_clean` and `java_clean`, as it does on the other clean fixtures.
- These cases do not sit behind `indexers()`. Nothing outside the binary is needed to run them, so they run in every `cargo test`.
- The SCIP writer is tested by reading its output back with the port's decoder, and against a file with characters outside the ASCII range, for the UTF-16 columns.
- The yardstick run is a measurement, not a test. Its numbers are written down; its code is not.
- CI needs no new tool for these languages: the front end is part of the binary.

## Stages

| Stage | Work | Done when |
| --- | --- | --- |
| 0 | A spike outside the fork: parse the yardstick's `main` files, count the error nodes, build the package graph, list the cycles, time it. The spike counts a package as used when a file imports a name from it and writes that name outside its imports. With no types resolved, that is an upper bound of what the lint will count. | Criteria 1 to 3 have numbers. Go on, or stop and report. |
| 1 | `module-cycle` end to end in the fork for both languages: detection, source sets, the SCIP writer, `Syntax::Kotlin`, `Syntax::Java`, fixtures. | The yardstick's cycles are reported, and the `kt_module_cycle`, `java_module_cycle`, `kt_clean` and `java_clean` fixtures pass. |
| 2 | Declarations, written types (parameters among them, used as receivers), and locals initialized by a constructor call, giving `shallow-module` and `tangle`. | Their fixtures pass. |
| 3 | Receivers whose type comes from a property, a field, a call's return type or a scope function's lambda, and the access rules, giving `field-leak`; the precision measurement. | Criterion 4. |
| 4 | Resolution in Java up to where Kotlin is, the Java fixtures; docs; CI; a pull request to the port if wanted. | Criteria 5 and 6. |

Each stage ends with a report of what was measured.

## Risks

- **Grammar.** `tree-sitter-kotlin-ng` 1.1.0 dates from January 2025. Syntax it does not know becomes error nodes, and whatever stands inside them is missed. Stage 0 measures this before anything is built.
- **Wrong references.** A heuristic can bind a name to the wrong symbol. The resolver writes a reference only when one symbol remains, and criterion 4 measures what slips through.
- **Value types.** A data class that holds a mutable object is not a value type. A wrong decision in either direction makes a false finding or a missed one; the precision measurement covers it.
- **Product flavors.** The same class name can exist in several flavors. Each is checked with `main` on its own, never with another.
- **Upstream.** The port is days old and rebases often. The branch starts from a pinned commit and takes the port's changes before a pull request.
- **Dependencies.** The fork depends on tree-sitter, two grammars and what they need to build. The original's one-dependency property does not carry over.
- **Scale.** The whole build the yardstick is part of has 25,549 files in `main`. It is not a criterion; its run time is reported once.

## Out of scope

References across modules in one model, Kotlin scripts (`.kts`), extension functions, property delegates, parsing `ya.make`, generated code.

## Open questions

- Whether a module's report strips the package prefix that all of its files share. The full package name is unambiguous and long; this is decided in stage 1 with the yardstick's report in hand.

## Decisions

- 2026-11-27: a source-level front end is chosen over `scip-java`, for the reasons above.
- 2026-11-27: the yardstick is the Android code base named in the success criteria.
- 2026-11-27: `module-cycle`, `shallow-module` and `field-leak` are all in scope, in the stage order above.
- 2026-11-27: the design is approved as presented.
- 2026-11-28, after the spec review: a Gradle module's Kotlin and Java files are one project; fields of value types are scalars, told through the index's symbol kinds; the fixtures follow the port's six families, each with the problem as its base.
- 2026-11-28, after the second review pass: the symbol kinds are listed in `scip.proto`'s one numbering, `StaticMethod` goes to methods only, enum entries are `EnumMember`, and a module's name falls back to its directory's name so it is never empty.
