# Design: a source-level front end for Kotlin and Java

Status: approved in discussion on 2026-11-27. Not implemented yet.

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

1. A run over `main` of all seven modules ends without a panic and takes under 5 seconds.
2. At least 99% of the Kotlin files parse with no tree-sitter error node. The others are listed.
3. Every `module-cycle` finding is true when checked against the imports and the uses. All of them are checked; the author of the code spot-checks.
4. Of 30 `field-leak` findings checked by hand, at least 24 are true.
5. Kotlin and Java versions of the port's Rust fixture families report the same keys as Rust.
6. `docs/languages.md` describes Kotlin and Java, and the README's tables have their rows.

The yardstick's numbers are written down in this repository; its code and its path are not.

## Architecture

### What stays

The lints (`src/lint`), the graph (`src/graph`), the report (`src/format`) and the model builder for indexed languages (`src/model/from_scip`) are used as they are. `from_scip` gains a `Syntax::Kotlin` and a `Syntax::Java`, which tell it how the two languages write what it reads from a file's text: comments, strings, imports, assignment, declared types.

### What is new

A front end under `src/languages/tree/` that turns source files into a SCIP index, the format the port already reads from `scip-python` and `scip-typescript`.

| Part | Does |
| --- | --- |
| `kotlin.rs`, `java.rs` | Hold the grammars and walk each file: the declarations, the imports, and every name the code writes outside `import` and `package` lines. |
| `table.rs` | The symbol table: every type, member and top-level function declared in the build, by fully qualified name, with what each type extends. |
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

The index is cached like the Python one, under `$XDG_CACHE_HOME/deslop-please/` (else `~/.cache/deslop-please/`), one directory per build, source-set selection and language. Its stamp holds the front end's version and every source file's hash, so a change to any file indexes the build again.

### Symbols

One scheme for both languages, in the descriptors the decoder already parses:

```
deslop-jvm kotlin runqueue 0 `com.example.runqueue.queue`/
deslop-jvm kotlin runqueue 0 `com.example.runqueue.queue`/RunQueue#items.
deslop-jvm kotlin runqueue 0 `com.example.runqueue.queue`/RunQueue#push().
deslop-jvm kotlin runqueue 0 `com.example.runqueue.queue`/`push`().
```

- The package field is the name of the Gradle module that declares the item.
- The first descriptor is the package. Its parts, split at the dots, are the module's path below the module's root.
- A type is a type descriptor (`#`), a field or a property a term (`.`), a function or a method a method descriptor (`(`, `)`).
- Each document starts with a definition occurrence for its package, as a `scip-python` document does.
- Each symbol is written once with its kind: class, method, function, field, property or constant.

### Resolution

A reference is written only when exactly one symbol of the build fits the name. Otherwise nothing is written for it. Reporting less is accepted; a wrong reference is a defect.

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
- **Sources** are `src/main/java` and `src/main/kotlin`. `--source-set <name>`, which can be given more than once, adds `src/<name>`, so a product flavor is checked together with `main` and never with another flavor.
- **Test code** is what the `test`, `androidTest` and `test*` source sets hold.
- **Without a manifest**, `--language kotlin` or `--language java` takes the current directory as the project, as the port does for a folder of Python scripts. This is how a `ya.make` tree is checked.
- **Modules** are the Gradle module, then the package, then its sub-packages, named by `package` declarations and not by directories. A file with no `package` line belongs to the module's root.
- The port's list of directories that hold no sources applies, `build` among them.

### What the lints read

| Lint | In Kotlin and Java |
| --- | --- |
| `module-cycle` | Packages whose code names each other's items in a circle. An `import` alone is no use. |
| `tangle` | Types and functions that know each other in a circle, across packages, or more than seven in one. |
| `field-leak` | Code outside a class that writes, indexes, reaches into or passes on one of its fields. Reading a scalar is no leak. |
| `shallow-module` | A package that shows more functions than it hides. `private` and `protected` members are hidden; `internal` and public ones are shown. |
| `wide-directory`, `long-file` | More than 15 entries in a directory, more than 2,000 lines in a file, counted as for every language. |

Items: classes, interfaces, objects, enums and annotation classes are types; properties and fields are fields; methods and constructors are functions; top-level functions and constants belong to the package. Scalars are primitives, boxed types, `String` and enums.

`q.items` reads the property `items`. `q.items = x`, `q.items += x`, `q.items++` and `q.items[0]` write it or reach into it. `q.items.add(x)` reaches into it. `q.limit` reads a scalar when `limit` is one.

### Command line

`--language kotlin` and `--language java` join the existing names, and `auto` finds Gradle modules below the start directory as it finds the other families. `--source-set <name>` is new and applies to Gradle projects only.

## Error handling

- A file that does not parse cleanly is still indexed for what did parse. The run ends with one line on stderr saying how many files had error nodes; criterion 2 is that number.
- A name that cannot be resolved produces no occurrence and no message.
- A file that cannot be read or decoded is an error naming its path, as for the other languages, and the run stops.
- The front end does not panic on input: it unwraps nothing that comes from a parsed file.
- A Gradle module with no Kotlin or Java file in the chosen source sets is left out, as a project with no sources is now.

## Testing

- Unit tests for the symbol table, the resolver and the SCIP writer, next to the code and named as the port names them.
- Fixtures under `tests/fixtures/` for each Rust fixture family, in Kotlin first and then in Java: `kt_module_cycle`, `kt_shallow`, `kt_field_leak`, `java_module_cycle`, `java_shallow`, `java_field_leak`. Each has a clean base and its variants under `tests/variants/`. `tests/languages.rs` gains the cases that check each reports the same keys as the Rust fixture.
- The SCIP writer is tested by reading its output back with the port's decoder.
- The yardstick run is a measurement, not a test. Its numbers are written down; its code is not.
- CI needs no new tool for these languages: the front end is part of the binary.

## Stages

| Stage | Work | Done when |
| --- | --- | --- |
| 0 | A spike outside the fork: parse the yardstick's `main` files, count the error nodes, build the package graph from the imports, list the cycles, time it. | Criteria 1 to 3 have numbers. Go on, or stop and report. |
| 1 | `module-cycle` end to end in the fork: detection, source sets, the SCIP writer, `Syntax::Kotlin`, fixtures. | The yardstick's cycles are reported and the fixtures pass. |
| 2 | Declarations and resolution of written types, giving `shallow-module` and `tangle`. | Their fixtures pass. |
| 3 | Receiver resolution, giving `field-leak`; the precision measurement. | Criterion 4. |
| 4 | The same fixtures in Java; docs; CI; a pull request to the port if wanted. | Criteria 5 and 6. |

Each stage ends with a report of what was measured.

## Risks

- **Grammar.** `tree-sitter-kotlin-ng` 1.1.0 dates from January 2025. Syntax it does not know becomes error nodes, and whatever stands inside them is missed. Stage 0 measures this before anything is built.
- **Wrong references.** A heuristic can bind a name to the wrong symbol. The resolver writes a reference only when one symbol fits; criterion 4 measures what slips through.
- **Product flavors.** The same class name can exist in several flavors. A run checks `main` together with the source sets named, never two flavors at once.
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
