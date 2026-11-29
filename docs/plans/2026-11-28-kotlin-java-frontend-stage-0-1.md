# Kotlin and Java Front End, Stages 0 and 1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development skill (recommended) or executing-plans skill to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make `deslop-please` report `module-cycle` on Kotlin and Java code without a build, after a spike has shown that the grammar and the speed hold on the yardstick.

**Architecture:** A new front end under `src/languages/tree/` parses every Kotlin and Java file with tree-sitter, builds one symbol table for the whole build, resolves each name the code writes, and writes a SCIP index. The port's decoder and `model/from_scip` read that index as they read `scip-python`'s, so the lints, the graph and the report do not change. This plan covers stage 0 and stage 1 of the spec; stages 2, 3 and 4 get their own plans, written from this plan's reports.

**Tech Stack:** Rust (edition 2024), tree-sitter 0.27.2, tree-sitter-kotlin-ng 1.1.0, tree-sitter-java 0.23.5, SCIP protobuf written by hand, `cargo test`.

**Spec:** `docs/specs/2026-11-27-kotlin-java-source-level-frontend-design.md`

---

## Read this before Task 1

**Where.** The fork is at `/Users/a-starch/work/project/oss/deslop-please`, branch `kotlin-java`, with `upstream` pointing at `Bor4brn/deslop-please`. Work on that branch. Stage 0 happens outside the fork, in `/Users/a-starch/work/project/oss/deslop-spike`, and nothing of it is committed.

**Toolchain.** Rust 1.100 from Homebrew (`cargo`, `rustc`, `rustfmt`, `clippy` on PATH), Apple clang (the grammars compile C). CI pins Rust 1.99.0, so use nothing released after 1.99.

**Checked already, in part.** On 2026-11-28 most of the code in this plan was assembled from these pages in a scratch copy of the fork, which is deleted and is not a starting point. What was assembled compiled and its tests passed, clippy with `-D warnings` was silent, and a read-only run on the yardstick took 1.1 seconds cold. The spike was assembled and tested after a first review of this plan; the branches that review corrected were not assembled again. The spike has since been run on the yardstick (`docs/measurements/2026-11-28-stage-0.md`). Its first run found no file, because it took the root for one module: it now reads the modules below the root, ends with an error when it finds nothing, and lists the nodes that did not parse. Its five tests pass. The code below was transcribed by hand, so a slip in it is possible: when a step fails, the plan's code is the first suspect, and the tests in the plan are what says what is right. `cargo fmt` reflows some of it; that is expected.

**`rust-analyzer` is not installed on this machine.** `tests/end_to_end.rs`, the Rust fixtures, and the tool run on its own Rust code fail before this plan's first change and after its last, with `rust-analyzer is not on PATH`. CI has it. Judge the suite by everything else, and do not install it for this plan.

**Tests are checked by mutation.** A test that passes with a rule and without it tests nothing. In each task's code-quality review the reviewer reverts some of the task's new rules in a scratch copy: a rule that no test catches is a finding. Task 1.1's first five tests let eight of its rules be deleted; the task now has ten.

**Reading a command's output.** A hook on this machine (RTK) rewrites shell commands and may collapse piped output to a one-line summary. To read raw output, redirect to a file: `cargo test > /tmp/out.txt 2>&1; tail -30 /tmp/out.txt`.

**Commands.** From the fork's root:

```bash
cargo test --release --no-fail-fast 2>&1 | tail -40          # the tests; add a test name to run one
cargo fmt --check                             # CI fails on unformatted code
cargo clippy --release --all-targets --locked -- -D warnings
```

`--locked` needs a `Cargo.lock` that lists every dependency. Task 1.1 commits the `Cargo.lock` that `cargo build` writes, so that `--locked` works from then on.

Always pass `--no-fail-fast`. Without it cargo stops at the first test binary that fails, which on this machine is `tests/end_to_end.rs`, and `tests/languages.rs`, where the Kotlin and Java cases live, never runs. Where a step says that every test passes, `tests/end_to_end.rs` is the exception.

**Conventions of the repository, which every task follows.**

- Tests sit next to the code in `#[cfg(test)] mod tests`, with names that read as sentences: `fn a_module_symbol_gives_its_package_and_path()`. Integration tests that run the binary are in `tests/languages.rs`.
- No `unwrap` on anything that comes from a parsed file. Unwrapping a value the code itself just built is fine.
- Commit messages are one plain English sentence, with no trailer: `Design the source-level front end for Kotlin and Java`. The clone's git email is already set to the GitHub noreply address.
- Run `cargo fmt` before every commit.

**The yardstick** is a private Android code base whose directory is not written in this repository: the coordinator sets `YARDSTICK` to it before the commands of Tasks 0.2 and 1.12. Seven Gradle modules, 782 source files, 193 in `main`. It is read, never written. Nothing from it is committed: no code, no path, and no name of its modules or of their flavors. Reports hold numbers, and where a file with error nodes is named, its path is shortened with `...` and carries neither the yardstick's name nor its code.

**`hal-guard`.** An OpenCode plugin blocks any tool call whose text names a HAL path, including read-only ones. Each repeat of the identical call prints one of seven chunks of the HAL rules; after the seventh the call runs. Read the chunks. This is expected and costs seven calls the first time a session touches the yardstick.

**What stage 1 declares.** Types (classes, interfaces, objects, enum classes, annotation classes), their methods and constructors, top-level functions, `const` properties and Java `static final` fields of a primitive or `String` type, and the entries of an enum. Properties and fields that are not constants are not declared in stage 1, so `field-leak` cannot fire yet. That is the spec's stage order, not an oversight.

## File structure

Stage 0, outside the fork:

```
deslop-spike/
  Cargo.toml
  src/main.rs        parses a module's files, counts error nodes, builds the package graph, lists cycles, times it
```

Stage 1, in the fork:

```
Cargo.toml                          Modify: three dependencies
src/scip/mod.rs                     Modify: read a document's language name
src/model/from_scip/mod.rs          Modify: Syntax::Kotlin and Syntax::Java, the syntax per document, mark_methods
src/model/from_scip/text.rs         Modify: the token reader, imports, test files for the two languages
src/languages/mod.rs                Modify: Language::Kotlin and Language::Java, Project::model with the build's index
src/languages/detect.rs             Modify: Gradle modules, source sets, loose projects for the two languages
src/languages/index.rs              Modify: cache_root is shared with jvm.rs
src/languages/jvm.rs                Create: the index of the build's JVM files, cached, built once a run
src/languages/tree/mod.rs           Create: the entry point, the facts a walker reads, lines and ranges, parallel parsing
src/languages/tree/kotlin.rs        Create: the Kotlin walker
src/languages/tree/java.rs          Create: the Java walker
src/languages/tree/table.rs         Create: the symbol table and the resolver
src/languages/tree/scip.rs          Create: the SCIP writer
src/main.rs                         Modify: --source-set, usage
tests/languages.rs                  Modify: the Kotlin and Java cases
tests/fixtures/kt_module_cycle/     Create: the module_cycle fixture in Kotlin, with moved, relayed and for_tests variants
tests/fixtures/java_module_cycle/   Create: the same in Java
tests/fixtures/kt_clean/            Create: the clean fixture in Kotlin
tests/fixtures/java_clean/          Create: the clean fixture in Java
docs/measurements/                  Create: one report per stage
```

Each new file has one job: `kotlin.rs` and `java.rs` turn a tree into facts and know no resolution; `table.rs` resolves and knows no grammar; `scip.rs` writes bytes and reads nothing; `jvm.rs` reads files, caches and calls the others.

---

# Stage 0: the spike

The spike answers three questions before anything is built in the fork: does the Kotlin grammar parse the yardstick's code, how fast is it, and which package cycles a simple import-and-use analysis finds. It is thrown away afterwards. Its code is not a starting point for stage 1: the front end in stage 1 is written against the port's tests.

The validation run already points at the answers: 392 files of the yardstick's 5 modules with sources, 1 with error nodes (0.26%), 1.1 seconds, and one `module-cycle` among five packages. The spike still has a job. It prints, for every edge of a cycle, the file and the import line that make it, which is what the hand check of criterion 3 needs and the tool's report does not give.

### Task 0.1: The spike crate and its parser

**Files:**
- Create: `/Users/a-starch/work/project/oss/deslop-spike/Cargo.toml`
- Create: `/Users/a-starch/work/project/oss/deslop-spike/src/main.rs`

- [x] **Step 1: Create the crate**

```bash
cargo init --vcs none /Users/a-starch/work/project/oss/deslop-spike
```

- [x] **Step 2: Add the dependencies**

Replace `[dependencies]` in `Cargo.toml` with:

```toml
[dependencies]
tree-sitter = "0.27.2"
tree-sitter-kotlin-ng = "1.1.0"
tree-sitter-java = "0.23.5"
```

- [x] **Step 3: Write the failing tests**

Replace `src/main.rs` with an empty `fn main() {}` followed by:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn read(kotlin: bool, text: &str) -> File {
        read_file("src/x", text, kotlin)
    }

    #[test]
    fn a_kotlin_file_gives_its_package_its_imports_and_its_types() {
        let file = read(
            true,
            "package net.socket\nimport net.kinds.Stream\nimport net.other.*\nimport net.third.Fourth as Four\n\nclass Socket\nobject Holder\n",
        );
        assert_eq!(file.package, "net.socket");
        assert_eq!(file.errors, 0);
        assert_eq!(
            file.imports,
            [
                ("net.kinds.Stream".to_owned(), "Stream".to_owned(), false, 2),
                ("net.other".to_owned(), "other".to_owned(), true, 3),
                ("net.third.Fourth".to_owned(), "Four".to_owned(), false, 4),
            ]
        );
        assert_eq!(file.types, ["Socket", "Holder"]);
    }

    #[test]
    fn a_java_file_gives_its_package_its_imports_and_its_types_and_counts_what_did_not_parse() {
        let file = read(
            false,
            "package net.socket;\nimport net.kinds.Stream;\nimport static net.other.Const.VALUE;\nimport net.third.*;\n\npublic final class Socket {\n    int broken = ;\n}\n",
        );
        assert_eq!(file.package, "net.socket");
        assert!(file.errors > 0, "{}", file.errors);
        // What did not parse is named by kinds, and only by kinds.
        let mut nodes = Vec::new();
        unparsed(file.tree.as_ref().expect("a tree").root_node(), "<tree>", &mut nodes);
        assert_eq!(nodes.len(), file.errors);
        assert_eq!(nodes, ["line 7: ERROR in field_declaration, holding [=]"]);
        assert_eq!(
            file.imports,
            [
                ("net.kinds.Stream".to_owned(), "Stream".to_owned(), false, 2),
                ("net.other.Const.VALUE".to_owned(), "VALUE".to_owned(), false, 3),
                ("net.third".to_owned(), "third".to_owned(), true, 4),
            ]
        );
        assert_eq!(file.types, ["Socket"]);
    }

    #[test]
    fn a_call_to_a_function_called_open_at_the_start_of_a_statement_does_not_parse() {
        // `open` is a soft keyword: the grammar reads it as a class modifier there.
        let broken = read(true, "class Owner {\n    fun open(id: Int) {\n        open(id, named = false)\n    }\n}\n");
        assert!(broken.errors > 0, "{}", broken.errors);
        // The same code, the callee named otherwise: it parses, and the class is declared.
        let control = read(true, "class Owner {\n    fun open(id: Int) {\n        openIt(id, named = false)\n    }\n}\n");
        assert_eq!(control.errors, 0);
        assert_eq!(control.types, ["Owner"]);
    }

    #[test]
    fn a_cycle_is_found_through_what_a_file_uses_and_not_through_a_dead_import() {
        let files = [
            read(true, "package net.kinds\nimport net.socket.LIMIT\n\nfun open(limit: Int): Int = limit + LIMIT\n"),
            read(
                false,
                "package net.socket;\nimport net.kinds.Opener;\n\npublic final class Socket {\n    public static int LIMIT = 16;\n    public static Opener make() { return null; }\n}\n",
            ),
            read(true, "package net.dead\nimport net.socket.LIMIT\n\nval untouched = 1\n"),
        ];
        let graph = Graph::of(&files);
        assert_eq!(
            graph.edges.keys().cloned().collect::<Vec<_>>(),
            [("net.kinds".to_owned(), "net.socket".to_owned()), ("net.socket".to_owned(), "net.kinds".to_owned())]
        );
        assert_eq!(graph.edges[&("net.kinds".to_owned(), "net.socket".to_owned())], "src/x:2: import net.socket.LIMIT");
        assert_eq!(
            strongly_connected(&graph.edges),
            [vec!["net.kinds".to_owned(), "net.socket".to_owned()]]
        );
    }

    #[test]
    fn files_are_found_in_the_modules_below_the_root_and_in_the_root_itself() {
        let root = std::env::temp_dir().join(format!("deslop-spike-{}", std::process::id()));
        for (relative, text) in [
            ("mod/src/main/java/a/A.java", "class A {}"),
            ("mod/src/main/kotlin/b/B.kt", "class B"),
            ("mod/src/main/kotlin/b/notes.txt", ""),
            ("mod/src/test/java/a/ATest.java", "class ATest {}"),
            ("mod/src/demo/kotlin/b/Demo.kt", "class Demo"),
            ("mod/build/src/main/java/a/Built.java", "class Built {}"),
            (".git/src/main/java/a/Hidden.java", "class Hidden {}"),
            ("src/main/kotlin/c/Top.kt", "class Top"),
        ] {
            let path = root.join(relative);
            std::fs::create_dir_all(path.parent().expect("a directory")).expect("the directory is made");
            std::fs::write(path, text).expect("the file is written");
        }
        let mut paths = Vec::new();
        collect(&root, &root, "main", &mut paths);
        let found: Vec<String> = paths
            .iter()
            .map(|path| path.strip_prefix(&root).expect("below the root").to_string_lossy().into_owned())
            .collect();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(found, ["mod/src/main/java/a/A.java", "mod/src/main/kotlin/b/B.kt", "src/main/kotlin/c/Top.kt"]);
    }
}
```

- [x] **Step 4: Run them to see them fail**

Run: `cd /Users/a-starch/work/project/oss/deslop-spike && cargo test 2>&1 | tail -20`
Expected: FAIL, `cannot find type `File``, and the same for `read_file`, `Graph` and `strongly_connected`. On the first build cargo's warnings about unused dependencies print last, so read the error lines and not only the tail.

- [x] **Step 5: Write the spike**

Replace `fn main() {}` with everything up to the test module:

```rust
//! The stage 0 spike: how many of a code base's Kotlin and Java files parse
//! with tree-sitter, how fast, and which package cycles imports and uses
//! make. Thrown away after its numbers are written down.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use tree_sitter::{Node, Parser, Tree};

/// One source file and what its tree says of it.
struct File {
    /// (what it imports, the name the file gives it, whether it is a star import, the line it is written on)
    imports: Vec<(String, String, bool, usize)>,
    /// The simple names of the types it declares, at any depth.
    types: Vec<String>,
    text: String,
    tree: Option<Tree>,
    errors: usize,
    /// The package it declares.
    package: String,
    /// Its path, as the run found it.
    name: String,
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.len() != 2 {
        eprintln!("usage: deslop-spike <root> <source-set>");
        std::process::exit(2);
    }
    let root = PathBuf::from(&arguments[0]);
    let started = Instant::now();
    let mut paths = Vec::new();
    collect(&root, &root, &arguments[1], &mut paths);
    let finding = started.elapsed();
    if paths.is_empty() {
        // No file is no answer: say so, rather than print that nothing failed to parse.
        eprintln!(
            "deslop-spike: no Kotlin or Java file of source set `{}` below {}",
            arguments[1],
            root.display()
        );
        std::process::exit(2);
    }

    let parsing = Instant::now();
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let batch = paths.len().div_ceil(threads).max(1);
    let mut slots: Vec<Option<File>> = paths.iter().map(|_| None).collect();
    std::thread::scope(|scope| {
        for (paths, slots) in paths.chunks(batch).zip(slots.chunks_mut(batch)) {
            scope.spawn(move || {
                for (path, slot) in paths.iter().zip(slots.iter_mut()) {
                    let text = std::fs::read_to_string(path).unwrap_or_default();
                    let kotlin = path.extension().is_some_and(|extension| extension == "kt");
                    *slot = Some(read_file(path.to_string_lossy().as_ref(), &text, kotlin));
                }
            });
        }
    });
    let files: Vec<File> = slots.into_iter().map(|slot| slot.expect("every file was read")).collect();
    let parsed = parsing.elapsed();

    let kotlin = files.iter().filter(|file| file.name.ends_with(".kt")).count();
    let with_errors = files.iter().filter(|file| file.errors > 0).count();
    println!("files: {} (kotlin {kotlin}, java {})", files.len(), files.len() - kotlin);
    println!(
        "files with error nodes: {with_errors} ({:.2}%)",
        100.0 * with_errors as f64 / files.len().max(1) as f64
    );
    println!("error nodes: {}", files.iter().map(|file| file.errors).sum::<usize>());
    println!("finding: {finding:?}; parsing on {threads} threads: {parsed:?}");
    for (path, file) in paths.iter().zip(&files) {
        if file.errors > 0 {
            println!("  {} errors: {}", path.strip_prefix(&root).unwrap_or(path).display(), file.errors);
            if let Some(tree) = &file.tree {
                let mut nodes = Vec::new();
                unparsed(tree.root_node(), "<tree>", &mut nodes);
                for node in &nodes {
                    println!("    {node}");
                }
            }
        }
    }

    let graphing = Instant::now();
    let graph = Graph::of(&files);
    let cycles = strongly_connected(&graph.edges);
    println!(
        "packages: {}; edges: {}; cycles: {}; graph: {:?}; total: {:?}",
        graph.packages.len(),
        graph.edges.len(),
        cycles.len(),
        graphing.elapsed(),
        started.elapsed()
    );
    for cycle in &cycles {
        println!("cycle: {}", cycle.join(" <-> "));
        for pair in cycle.iter().flat_map(|from| cycle.iter().map(move |to| (from, to))) {
            if let Some(evidence) = graph.edges.get(&(pair.0.clone(), pair.1.clone())) {
                println!("    {} -> {}: {}", pair.0, pair.1, evidence);
            }
        }
    }
}

/// Every Kotlin and Java file of `source_set` below `directory`, outside `build`:
/// in the modules below `root` or in `root` itself, in their `java` or `kotlin` directory.
fn collect(root: &Path, directory: &Path, source_set: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !name.starts_with('.') && name != "build" {
                collect(root, &path, source_set, out);
            }
        } else if let Ok(relative) = path.strip_prefix(root) {
            let relative = relative.to_string_lossy().replace('\\', "/");
            let parts: Vec<&str> = relative.split('/').collect();
            // The root may hold modules (`module/src/main/kotlin/..`) or be one (`src/main/kotlin/..`).
            let in_source_set = ["java", "kotlin"]
                .iter()
                .any(|sources| parts.windows(3).any(|window| *window == ["src", source_set, sources]));
            if in_source_set && (relative.ends_with(".kt") || relative.ends_with(".java")) {
                out.push(path);
            }
        }
    }
}

fn read_file(name: &str, text: &str, kotlin: bool) -> File {
    let language: tree_sitter::Language = if kotlin {
        tree_sitter_kotlin_ng::LANGUAGE.into()
    } else {
        tree_sitter_java::LANGUAGE.into()
    };
    let mut parser = Parser::new();
    // A grammar that ships with the binary always loads.
    parser.set_language(&language).expect("a bundled grammar");
    let tree = parser.parse(text, None);
    let mut file = File {
        imports: Vec::new(),
        types: Vec::new(),
        text: text.to_owned(),
        tree,
        errors: 0,
        package: String::new(),
        name: name.to_owned(),
    };
    if let Some(tree) = &file.tree {
        let mut reader = Reader {
            text,
            kotlin,
            package: String::new(),
            imports: Vec::new(),
            types: Vec::new(),
        };
        reader.children(tree.root_node());
        let Reader {
            package, imports, types, ..
        } = reader;
        file.package = package;
        file.imports = imports;
        file.types = types;
        file.errors = errors(tree.root_node());
    } else {
        // Only a timeout or a cancellation gives no tree; count it as unreadable.
        file.errors = 1;
    }
    file
}

struct Reader<'a> {
    text: &'a str,
    kotlin: bool,
    package: String,
    imports: Vec<(String, String, bool, usize)>,
    types: Vec<String>,
}

impl Reader<'_> {
    fn text(&self, node: Node) -> &str {
        node.utf8_text(self.text.as_bytes()).unwrap_or_default()
    }

    fn children(&mut self, node: Node) {
        for child in node.children(&mut node.walk()) {
            self.visit(child);
        }
    }

    fn visit(&mut self, node: Node) {
        match (self.kotlin, node.kind()) {
            (true, "package_header") => {
                let mut cursor = node.walk();
                for name in node.named_children(&mut cursor) {
                    self.package = self.text(name).to_owned();
                }
            }
            (false, "package_declaration") => {
                let mut cursor = node.walk();
                for name in node.named_children(&mut cursor) {
                    if matches!(name.kind(), "identifier" | "scoped_identifier") {
                        self.package = self.text(name).to_owned();
                    }
                }
            }
            (true, "import") | (false, "import_declaration") => {
                let parts: Vec<Node> = node.children(&mut node.walk()).collect();
                let target = parts
                    .iter()
                    .find(|part| matches!(part.kind(), "qualified_identifier" | "identifier" | "scoped_identifier"))
                    .map(|part| self.text(*part).to_owned())
                    .unwrap_or_default();
                // Kotlin writes an unnamed `*`; Java a named `asterisk`.
                let star = parts.iter().any(|part| matches!(part.kind(), "*" | "asterisk"));
                let alias = parts
                    .windows(2)
                    .find(|pair| pair[0].kind() == "as")
                    .map(|pair| self.text(pair[1]).to_owned());
                let name = alias.or_else(|| target.rsplit('.').next().map(str::to_owned)).unwrap_or_default();
                self.imports.push((target, name, star, node.start_position().row + 1));
            }
            (
                _,
                "class_declaration" | "object_declaration" | "interface_declaration" | "enum_declaration"
                | "record_declaration" | "annotation_type_declaration",
            ) => {
                if let Some(name) = node.child_by_field_name("name") {
                    self.types.push(self.text(name).to_owned());
                }
                self.children(node);
            }
            _ => self.children(node),
        }
    }
}

fn errors(node: Node) -> usize {
    let mut count = usize::from(node.is_error() || node.is_missing());
    for child in node.children(&mut node.walk()) {
        count += errors(child);
    }
    count
}

/// Each node that did not parse, outermost first: its line, its kind, its
/// parent's kind and the kinds of what it holds. Kinds, never the code.
fn unparsed(node: Node, parent: &str, out: &mut Vec<String>) {
    if node.is_error() || node.is_missing() {
        let children: Vec<&str> = node.children(&mut node.walk()).map(|child| child.kind()).collect();
        out.push(format!(
            "line {}: {} in {}, holding [{}]",
            node.start_position().row + 1,
            node.kind(),
            parent,
            children.join(" ")
        ));
    }
    for child in node.children(&mut node.walk()) {
        unparsed(child, node.kind(), out);
    }
}

/// The names a file writes outside its `package` and `import` lines.
fn names(node: Node, text: &str, out: &mut HashSet<String>) {
    if matches!(node.kind(), "import" | "import_declaration" | "package_header" | "package_declaration") {
        return;
    }
    if matches!(node.kind(), "identifier" | "type_identifier") {
        out.insert(node.utf8_text(text.as_bytes()).unwrap_or_default().to_owned());
    }
    for child in node.children(&mut node.walk()) {
        names(child, text, out);
    }
}

/// The package graph: which package uses which, and the import that makes it so.
struct Graph {
    packages: BTreeSet<String>,
    /// (from, to) -> `file:line: import ...`
    edges: BTreeMap<(String, String), String>,
}

impl Graph {
    /// A package uses another when a file of it imports a name from there and
    /// writes that name outside its imports. With no types resolved, this is
    /// an upper bound of what the linter will count.
    fn of(files: &[File]) -> Graph {
        let packages: BTreeSet<String> =
            files.iter().map(|file| file.package.clone()).filter(|package| !package.is_empty()).collect();
        let types: BTreeMap<&str, BTreeSet<&str>> = files.iter().fold(BTreeMap::new(), |mut by, file| {
            by.entry(file.package.as_str())
                .or_default()
                .extend(file.types.iter().map(String::as_str));
            by
        });
        let mut edges = BTreeMap::new();
        for file in files {
            let mut used = HashSet::new();
            if let Some(tree) = &file.tree {
                names(tree.root_node(), &file.text, &mut used);
            }
            for (target, imported, star, line) in &file.imports {
                let Some(to) = package_of(target, &packages) else {
                    continue;
                };
                if *to == file.package {
                    continue;
                }
                let used = if *star {
                    types
                        .get(to.as_str())
                        .is_some_and(|declared| declared.iter().any(|kind| used.contains(*kind)))
                } else {
                    used.contains(imported)
                };
                if used {
                    edges.entry((file.package.clone(), to.clone())).or_insert_with(|| {
                        format!("{}:{line}: import {target}{}", file.name, if *star { ".*" } else { "" })
                    });
                }
            }
        }
        Graph { packages, edges }
    }
}

/// The package that the longest start of `target` names.
fn package_of<'a>(target: &str, packages: &'a BTreeSet<String>) -> Option<&'a String> {
    let parts: Vec<&str> = target.split('.').collect();
    (1..=parts.len())
        .rev()
        .filter_map(|length| packages.get(&parts[..length].join(".")))
        .next()
}

struct Tarjan<'a> {
    graph: HashMap<&'a str, Vec<&'a str>>,
    index: HashMap<&'a str, usize>,
    low: HashMap<&'a str, usize>,
    stack: Vec<&'a str>,
    on_stack: HashSet<&'a str>,
    next: usize,
    components: Vec<Vec<String>>,
}

/// The packages that use each other in a circle, each sorted.
fn strongly_connected(edges: &BTreeMap<(String, String), String>) -> Vec<Vec<String>> {
    let pairs: Vec<(&str, &str)> = edges.keys().map(|(from, to)| (from.as_str(), to.as_str())).collect();
    let mut walk = Tarjan {
        graph: HashMap::new(),
        index: HashMap::new(),
        low: HashMap::new(),
        stack: Vec::new(),
        on_stack: HashSet::new(),
        next: 0,
        components: Vec::new(),
    };
    for &(from, to) in &pairs {
        walk.graph.entry(from).or_default().push(to);
        walk.graph.entry(to).or_default();
    }
    let nodes: Vec<&str> = walk.graph.keys().copied().collect();
    for node in nodes {
        if !walk.index.contains_key(node) {
            visit(&mut walk, node);
        }
    }
    walk.components.retain(|component| component.len() > 1);
    for component in &mut walk.components {
        component.sort();
    }
    walk.components.sort();
    walk.components
}

fn visit<'a>(walk: &mut Tarjan<'a>, node: &'a str) {
    walk.index.insert(node, walk.next);
    walk.low.insert(node, walk.next);
    walk.next += 1;
    walk.stack.push(node);
    walk.on_stack.insert(node);
    for at in 0..walk.graph[node].len() {
        let to = walk.graph[node][at];
        if !walk.index.contains_key(to) {
            visit(walk, to);
            walk.low.insert(node, walk.low[node].min(walk.low[to]));
        } else if walk.on_stack.contains(to) {
            walk.low.insert(node, walk.low[node].min(walk.index[to]));
        }
    }
    if walk.low[node] == walk.index[node] {
        let mut component = Vec::new();
        while let Some(top) = walk.stack.pop() {
            walk.on_stack.remove(top);
            component.push(top.to_owned());
            if top == node {
                break;
            }
        }
        walk.components.push(component);
    }
}
```

An edge's evidence reads `src/x:2: import net.socket.LIMIT`: the file, the line and the import.

- [x] **Step 6: Run the tests**

Run: `cd /Users/a-starch/work/project/oss/deslop-spike && cargo test 2>&1 | tail -30`
Expected: `5 passed`. The first build compiles two C grammars, which takes a minute.

- [x] **Step 7: Fix what the tests show about node shapes**

If a test fails on an import or a package, print the tree and read it: put `eprintln!("{}", tree.root_node().to_sexp())` in `read_file`, run `cargo test -- --nocapture`, and compare with the grammar's `src/node-types.json` under `~/.cargo/registry/src/*/tree-sitter-kotlin-ng-1.1.0/` or `tree-sitter-java-0.23.5/`. Fix the node kinds in `Reader::visit`, then remove the `eprintln!`.

The spike has no repository, so nothing is committed.

### Task 0.2: Run the spike on the yardstick

**Files:**
- Create: `/Users/a-starch/work/project/oss/deslop-spike/stage-0.txt` (the output, kept outside both repositories)

- [x] **Step 1: Run it**

With the directory behind a variable, the command names no HAL path. A call that does name one is stopped by `hal-guard` until it has printed its seven chunks; repeat the identical call until it runs.

```bash
cd /Users/a-starch/work/project/oss/deslop-spike && cargo run --release -- "$YARDSTICK" main > stage-0.txt 2>&1; cat stage-0.txt
```

Expected: a first line `files: 193 (kotlin N, java M)`, then the error count and each file with error nodes, a line per node that did not parse (its line, its kind, its parent's kind and what it holds, by kinds only), the timings, the graph's size and the cycles with an evidence line per edge. The root holds the modules, one directory each. A root or a source set that matches nothing makes the spike say `no Kotlin or Java file of source set` and exit with 2: an empty run must not read as a clean one.

- [x] **Step 2: Check the two numbers that decide**

Read `stage-0.txt` and write the two down:

- the percentage of files with error nodes. Criterion 2 of the spec asks for at most 1%.
- the parsing time. Criterion 1 asks for the whole run under 5 seconds; parsing is its largest part.

### Task 0.3: Check the cycles by hand

**Files:**
- Create: `/Users/a-starch/work/project/oss/deslop-please/docs/measurements/2026-11-28-stage-0.md`

- [x] **Step 1: Read every edge of every cycle**

For each `cycle:` line in `stage-0.txt`, open each file named under it and read the line of the import. A cycle is **true** when, for every edge, the imported name is written in that file as a use: in a type, a call, an inheritance clause or an argument. It is **false** when the only place the name is written is a declaration of the file's own (a class or function with the same name), a parameter or local variable, or a string. The spike counts any identifier, so false cycles are expected and are what stage 1 removes.

This step reads HAL files: `hal-guard` stops the first calls of a session again. Repeat each call until it runs.

- [x] **Step 2: Write the report**

Create `docs/measurements/2026-11-28-stage-0.md` in the fork:

```markdown
# Stage 0: the spike on the yardstick

Date: 2026-11-28. Tool: the spike in `deslop-spike`, thrown away; tree-sitter 0.27.2,
tree-sitter-kotlin-ng 1.1.0, tree-sitter-java 0.23.5. The yardstick is a private Android
code base: seven Gradle modules, 782 source files, 193 of them in `main`. Only numbers
are written here.

## Criterion 2: files that parse

| Measure | Value |
| --- | --- |
| Files in `main` | 193 (Kotlin N, Java M) |
| Files with error nodes | K (P%) |
| Error nodes | E |

Files with error nodes, and what does not parse in them:

- `src/main/.../X.kt`: 2 error nodes (write here what the syntax is, by kind: the node's kind and its parent's, never the code)

## Criterion 1: time

| Measure | Value |
| --- | --- |
| Finding the files | F ms |
| Parsing on 12 threads | P ms |
| Package graph | G ms |
| Total | T ms |

## Criterion 3: the cycles

A package uses another when a file of it imports a name from there and writes that name
outside its imports. No types are resolved, so this is an upper bound of what the linter
counts.

Cycles found: C. Checked by hand: all.

| Cycle | Packages | True or false, and why |
| --- | --- | --- |
| 1 | `a <-> b` | true: both edges are uses in code |

## Decision

Go on, or stop: GO or NO-GO, with the reason in one sentence.
```

Fill every placeholder from `stage-0.txt` and from the check. For the syntax that does not parse, copy the node kinds from the lines `stage-0.txt` prints under the file, never the code.

- [x] **Step 3: Commit the report**

```bash
cd /Users/a-starch/work/project/oss/deslop-please
git add docs/measurements/2026-11-28-stage-0.md
git commit -m "Record the stage 0 spike on the yardstick"
git push
```

### Task 0.4: The go or no-go

**Files:** none

- [x] **Step 1: Apply the rule and report to the user**

Report to the user whatever the numbers are. On GO the report is all the pause there is: go on to Task 1.1 without waiting for an answer. On NO-GO stop and wait.

- **GO** when error files are at most 1% and parsing takes under 3 seconds. Say so and go on to Task 1.1.
- **NO-GO** when error files are above 1%: the grammar does not read this code well enough. Do not start stage 1. Report which syntax failed, from the report's list, and name the alternative to try next: `tree-sitter-kotlin` 0.3.8 (fwcd), or a grammar pinned by the yardstick's Kotlin version.
- Parsing between 3 and 5 seconds is a GO with a note: criterion 1 is at risk, and Task 1.11 measures the whole run.

---

---

# Stage 1: `module-cycle` on Kotlin and Java, in the fork

Start stage 1 only on GO from Task 0.4. Tasks 1.1 to 1.3 each end with every test passing; Tasks 1.4 to 1.6 build the front end with unit tests and no user-visible change; Tasks 1.7 to 1.9 join it to the command line; Tasks 1.10 and 1.11 close the stage.

### Task 1.1: `Syntax::Kotlin` and `Syntax::Java` in the model's text

The model reads each file's text through `Text`, which tokenizes it. The two languages get their token rules here, so that everything else can be built on them.

**Files:**
- Modify: `Cargo.toml`
- Modify: `src/model/from_scip/mod.rs`
- Modify: `src/model/from_scip/text.rs`

- [x] **Step 1: Add the dependencies**

In `Cargo.toml`, after `serde_json = "1.0.154"`:

```toml

# The Kotlin and Java front end reads files with tree-sitter and its grammars.
tree-sitter = "0.27.2"
tree-sitter-kotlin-ng = "1.1.0"
tree-sitter-java = "0.23.5"
```

- [x] **Step 2: Write the failing tests**

After the `access` helper in `mod tests`, and at the end of `mod tests`, in `src/model/from_scip/text.rs`:

```rust
    /// The text of every token of `text` but a line break.
    fn token_texts(text: &str, syntax: Syntax) -> Vec<String> {
        let source = Text::new(text.to_owned(), syntax);
        source
            .tokens
            .iter()
            .filter(|token| token.kind != Kind::Newline)
            .map(|token| source.token_text(*token).to_owned())
            .collect()
    }

```

```rust
    #[test]
    fn kotlin_reads_nested_comments_raw_strings_and_its_imports() {
        let text = "package p\nimport a.b.C\nimport a.b.D as Other\n\n/* one /* two */ still a comment */\nval raw = \"\"\"a \" b\"\"\"  // c\nval t = \"${C.x} done\"\nval `odd name` = Other.y\n";
        let source = Text::new(text.to_owned(), Syntax::Kotlin);
        assert_eq!(source.lines(), 8);
        let imports: Vec<&str> = source
            .imports()
            .iter()
            .map(|&(start, end)| &text[start..end])
            .collect();
        assert_eq!(imports, ["import a.b.C", "import a.b.D as Other"]);
        for token in &source.tokens {
            assert!(text.is_char_boundary(token.start) && text.is_char_boundary(token.end));
        }
        // The nested comment ends at its last `*/`: none of it is read as code.
        assert!(
            source
                .tokens
                .iter()
                .all(|token| !source.token_text(*token).starts_with("still")),
            "{:?}",
            token_texts(text, Syntax::Kotlin)
        );
        // A raw string of three quotes is one token, a quote inside and all.
        let raw = source.tokens[source.token_at(text.find("\"\"\"").unwrap()).unwrap()];
        assert_eq!(source.token_text(raw), "\"\"\"a \" b\"\"\"");
        // A name in backticks is one identifier, backticks and all.
        let odd = source.tokens[source.token_at(text.find("`odd").unwrap()).unwrap()];
        assert_eq!(
            (odd.kind, source.token_text(odd)),
            (Kind::Ident, "`odd name`")
        );
    }

    #[test]
    fn java_reads_text_blocks_characters_and_its_imports() {
        let text = "package p;\nimport a.b.*;\nimport static a.b.C.x;\n\nclass A {\n    char c = '\\'';\n    String s = \"/* not a comment */\";\n    String block = \"\"\"\n        a \" b\n        \"\"\";\n    int n = 1 / 2;\n}\n";
        let source = Text::new(text.to_owned(), Syntax::Java);
        let imports: Vec<&str> = source
            .imports()
            .iter()
            .map(|&(start, end)| &text[start..end])
            .collect();
        assert_eq!(imports, ["import a.b.*;", "import static a.b.C.x;"]);
        // A text block is one string, across its lines and with a `"` inside.
        let block = source.tokens[source.token_at(text.find("\"\"\"").unwrap()).unwrap()];
        assert_eq!(
            source.token_text(block),
            "\"\"\"\n        a \" b\n        \"\"\""
        );
        // Java writes no regular expressions: `/` is a division, one character.
        let slash = source.token_at(text.rfind('/').unwrap()).unwrap();
        assert_eq!(source.token_text(source.tokens[slash]), "/");
        // After a name the script reader takes for an operator, `of`, too.
        assert_eq!(
            token_texts("int half = of / 2; // half\n", Syntax::Java),
            ["int", "half", "=", "of", "/", "2", ";"]
        );
    }

    #[test]
    fn what_kotlin_and_java_code_do_with_a_field() {
        let (kotlin, java) = (Syntax::Kotlin, Syntax::Java);
        assert_eq!(access("q.items[0] = 1\n", kotlin, "items"), Access::Write);
        assert_eq!(access("q.items += 1\n", kotlin, "items"), Access::Write);
        assert_eq!(access("q.items++\n", kotlin, "items"), Access::Write);
        assert_eq!(
            access("if (q.state == State.PAID)\n", java, "state"),
            Access::Use
        );
        assert_eq!(access("q.items.add(x);\n", java, "items"), Access::Use);
        assert_eq!(access("val n = q.limit\n", kotlin, "limit"), Access::Use);
        assert_eq!(
            access("fun f(items: Int) = 1\n", kotlin, "items"),
            Access::Read
        );
    }

    #[test]
    fn a_kotlin_constant_that_ends_with_its_line_is_a_scalar() {
        // No `;` and no `}` end it: the next declaration, on its own line, does.
        let text = "const val MOST = 16\nconst val LEAST = 1\n";
        let source = Text::new(text.to_owned(), Syntax::Kotlin);
        let at = source.position(text.find("MOST").unwrap());
        assert_eq!(source.declared(at), Declared::Initialized(true));
    }

    #[test]
    fn a_number_ends_where_a_kotlin_range_begins() {
        assert_eq!(
            token_texts("for (i in 0..n) {}", Syntax::Kotlin),
            ["for", "(", "i", "in", "0", "..", "n", ")", "{", "}"]
        );
        assert_eq!(
            token_texts("for (i in 1..<n) {}", Syntax::Kotlin),
            ["for", "(", "i", "in", "1", "..<", "n", ")", "{", "}"]
        );
        assert_eq!(
            token_texts("val half = 1.5", Syntax::Kotlin),
            ["val", "half", "=", "1.5"]
        );
        // In Python and TypeScript `1..2` is still one number.
        for syntax in [Syntax::Python, Syntax::Script] {
            assert_eq!(token_texts("x[1..2]", syntax), ["x", "[", "1..2", "]"]);
        }
    }

    #[test]
    fn a_kotlin_or_java_block_body_is_read_as_a_typescript_one() {
        // Whether the body computes, and how many names it calls.
        let body = |text: &str, function: &str, syntax| {
            let source = Text::new(text.to_owned(), syntax);
            let name = source.position(text.find(function).unwrap());
            let whole = Range {
                start: Position { line: 0, column: 0 },
                end: source.position(text.len()),
            };
            (
                source.computes(name, whole),
                source
                    .calls_only_names(name, whole)
                    .map(|(_, calls)| calls.len()),
            )
        };
        assert_eq!(
            body("size(): number { items.size }", "size", Syntax::Script),
            (false, Some(0))
        );
        assert_eq!(
            body("fun size(): Int { items.size }", "size", Syntax::Kotlin),
            (false, Some(0))
        );
        assert_eq!(
            body("clear(): void { items.clear(); }", "clear", Syntax::Script),
            (false, Some(1))
        );
        assert_eq!(
            body("void clear() { items.clear(); }", "clear", Syntax::Java),
            (false, Some(1))
        );
        // A body that computes, and a brace and an arrow inside the parameters.
        assert_eq!(
            body("total(): number { count + 1 }", "total", Syntax::Script),
            (true, None)
        );
        assert_eq!(
            body("fun total(): Int { count + 1 }", "total", Syntax::Kotlin),
            (true, None)
        );
        assert_eq!(
            body(
                "f(cb: () => void = () => {}) { items.size }",
                "f(",
                Syntax::Script
            ),
            (false, Some(0))
        );
        assert_eq!(
            body(
                "fun f(cb: () -> Unit = {}) { items.size }",
                "f(",
                Syntax::Kotlin
            ),
            (false, Some(0))
        );
    }

    #[test]
    fn the_punctuation_only_kotlin_and_java_write_is_one_token_each() {
        let source = Text::new(
            "val x = a?.b ?: c::d\nlist.map { x -> x }\nfor (i in 0..<n) print(i)\nval range = 0..n\n"
                .to_owned(),
            Syntax::Kotlin,
        );
        let punctuation: Vec<&str> = source
            .tokens
            .iter()
            .filter(|token| token.kind == Kind::Punct)
            .map(|token| source.token_text(*token))
            .collect();
        assert_eq!(
            punctuation,
            ["=", "?.", "?:", "::", ".", "->", "..<", "=", ".."]
        );
    }
```

At the end of `mod tests` in `src/model/from_scip/mod.rs`:

```rust
    #[test]
    fn the_two_languages_name_modules_by_their_packages_and_tests_by_their_source_sets() {
        let symbol = |text: &'static str| Symbol::parse(text).unwrap().unwrap();
        let kotlin = symbol("deslop-jvm kotlin runqueue 0 `runqueue.queue.ring`/RunQueue#items.");
        assert_eq!(
            module_path(Syntax::Kotlin, &kotlin).unwrap(),
            ["runqueue", "queue", "ring"]
        );
        let loose = symbol("deslop-jvm java app 0 File#");
        assert_eq!(
            module_path(Syntax::Java, &loose).unwrap(),
            Vec::<String>::new()
        );
        // A package named by nothing is the root too.
        let unnamed = symbol("deslop-jvm kotlin app 0 ``/File#");
        assert_eq!(
            module_path(Syntax::Kotlin, &unnamed).unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(Syntax::of("kotlin"), Some(Syntax::Kotlin));
        assert_eq!(Syntax::of("java"), Some(Syntax::Java));
        assert_eq!(Syntax::of("python"), None);
        for syntax in [Syntax::Kotlin, Syntax::Java] {
            assert!(is_test_file(syntax, "src/test/java/a/T.kt"));
            assert!(is_test_file(syntax, "src/androidTest/kotlin/a/T.kt"));
            assert!(is_test_file(syntax, "src/testFixtures/java/a/T.kt"));
            assert!(!is_test_file(syntax, "src/main/java/com/x/testing/T.kt"));
            assert!(!is_test_module(syntax, "test"));
        }
    }

    #[test]
    fn a_kotlin_or_java_package_is_a_module_as_it_is_named() {
        let symbol = |text: &'static str| Symbol::parse(text).unwrap().unwrap();
        let module = |syntax, text| module_path(syntax, &symbol(text)).unwrap();
        assert_eq!(
            module(
                Syntax::Kotlin,
                "deslop-jvm kotlin org.example.index 0 `org.example.index`/Table#put."
            ),
            ["org", "example", "index"]
        );
        assert_eq!(
            module(Syntax::Java, "deslop-jvm java app 0 `index`/Table#put."),
            ["index"]
        );
        assert_eq!(
            module(
                Syntax::Kotlin,
                "deslop-jvm kotlin app 0 `src.tools`/Tool#run."
            ),
            ["src", "tools"]
        );
        // Python's is still normalized there: its `index` is a file's stem.
        assert_eq!(
            module(
                Syntax::Python,
                "scip-python python api 0 `app.index`/Row#name."
            ),
            ["app"]
        );
    }

    #[test]
    fn a_kotlin_or_java_method_takes_an_instance_but_a_constructor_or_a_static_method_does_not() {
        let mut builder = Builder::new(Syntax::Kotlin, "app");
        let root = builder.tree.root();
        let item = |name: &str, kind, parent| Item {
            name: name.to_owned(),
            owner: root,
            module: None,
            file: None,
            kind,
            parent,
            trait_impl: false,
            takes_self: false,
            holds_nothing: false,
        };
        let parent = Some(ItemId::new(0));
        builder.items.push(item("Queue", ItemKind::Type, None));
        builder.symbol_of.push("Queue");
        // A method's symbol is its name here.
        for (name, kind) in [
            ("Queue::size", Some(METHOD)),
            ("Queue::init", Some(CONSTRUCTOR)),
            ("Queue::of", Some(STATIC_METHOD)),
            ("Queue::clear", None),
        ] {
            builder.items.push(item(name, ItemKind::Function, parent));
            builder.symbol_of.push(name);
            if let Some(kind) = kind {
                builder.kinds.insert(name, kind);
            }
        }
        builder.mark_methods();
        for (method, takes_self) in builder.items[1..].iter().zip([true, false, false, true]) {
            assert_eq!(method.takes_self, takes_self, "{}", method.name);
        }
    }
```

Two tests that are already there gain what the two languages add to what they check. At the end of `fn modules_are_named_as_the_language_names_them() {` in `src/model/from_scip/mod.rs`:

```rust
        // A Kotlin or Java file's path names no module: its package does.
        for syntax in [Syntax::Kotlin, Syntax::Java] {
            assert!(file_module_path(syntax, "src/main/java/a/T.kt").is_empty());
        }
```

And at the end of `fn what_a_definition_declares() {` in `src/model/from_scip/text.rs`:

```rust
        let kotlin = Syntax::Kotlin;
        assert_eq!(
            declared("val size: Int\n", kotlin, "size"),
            Declared::Annotated(true)
        );
        assert_eq!(
            declared("val items: List<Item>\n", kotlin, "items"),
            Declared::Annotated(false)
        );
        // A bare name the list does not hold: the list alone decides.
        assert_eq!(
            declared("val name: CharSequence\n", kotlin, "name"),
            Declared::Annotated(false)
        );
        // No `;` ends the type: the next line does.
        assert_eq!(
            declared("val size: Int\nfun clear() {}\n", kotlin, "size"),
            Declared::Annotated(true)
        );
```

- [x] **Step 3: Run them to see them fail**

Run: `cargo test --release -- from_scip 2>&1 | tail -30`
Expected: FAIL with `error[E0599]: no variant named `Kotlin` found for enum `Syntax``.

- [x] **Step 4: Add the two syntaxes**

In `src/model/from_scip/mod.rs`:

The enum and what chooses one:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    Python,
    /// TypeScript and JavaScript.
    Script,
    Kotlin,
    Java,
}

impl Syntax {
    /// The syntax of a document written in `language`, when the tool reads that language.
    pub fn of(language: &str) -> Option<Syntax> {
        match language {
            "kotlin" => Some(Syntax::Kotlin),
            "java" => Some(Syntax::Java),
            _ => None,
        }
    }
}
```

`build` does not change in this task. The line that lets a document choose its own syntax reads `Document.language`, which Task 1.2 adds to the decoder, so that line is Task 1.2's. Until then `Syntax::of` is unused and `Syntax::Java` is never made.

`module_path` and `file_module_path` get their arms. A file with no `package` line is the module's root:

```rust
/// The module a symbol is in, or is, below its package: the dotted name of
/// Python's first descriptor, `app.store.table`; the directories and file of
/// TypeScript's, `src/store/`table.ts``; for Kotlin and Java the package's
/// parts, as it names them.
fn module_path(syntax: Syntax, symbol: &Symbol) -> Option<Vec<String>> {
    let namespaces = symbol.namespaces();
    let path: Vec<String> = match syntax {
        Syntax::Python => namespaces.first()?.split('.').map(str::to_owned).collect(),
        Syntax::Script => namespaces.iter().map(|&name| name.to_owned()).collect(),
        Syntax::Kotlin | Syntax::Java => {
            // A package is a module as it is named: no part is a folder or a file's stem.
            return Some(match namespaces.first().copied() {
                // No `package` line, or an empty one: the module's root.
                None | Some("") => Vec::new(),
                Some(package) => package.split('.').map(str::to_owned).collect(),
            });
        }
    };
    Some(normal_path(syntax, path))
}

/// The module of the file at `path`, for a document whose index does not say.
fn file_module_path(syntax: Syntax, path: &str) -> Vec<String> {
    if matches!(syntax, Syntax::Kotlin | Syntax::Java) {
        return Vec::new();
    }
    let path = match syntax {
        Syntax::Python => path.trim_end_matches(".py"),
        Syntax::Script => path,
        Syntax::Kotlin | Syntax::Java => unreachable!("checked above"),
    };
    normal_path(syntax, path.split('/').map(str::to_owned).collect())
}

```

`is_test_file` starts with the two languages, and a package is never test code by its name. Both functions keep a `match syntax` below, which gets one arm more, so that it stays exhaustive:

```rust
        Syntax::Kotlin | Syntax::Java => unreachable!("the two languages returned above"),
```

The functions:

```rust
/// Python's `test_x.py`, `x_test.py`, `conftest.py` and what `tests/` holds;
/// TypeScript's `x.test.ts`, `x.spec.ts`, `x.stories.tsx`, and what
/// `__tests__/`, `tests/` and the like hold; Kotlin's and Java's: what the
/// test source sets hold.
fn is_test_file(syntax: Syntax, path: &str) -> bool {
    if matches!(syntax, Syntax::Kotlin | Syntax::Java) {
        // A Gradle module's tests are in a source set of their own.
        let parts: Vec<&str> = path.split('/').collect();
        return parts
            .windows(2)
            .any(|pair| pair[0] == "src" && is_test_source_set(pair[1]));
    }
    let mut parts: Vec<&str> = path.split('/').collect();
    let file = parts.pop().unwrap_or_default();
    let directories = [
        "tests",
        "test",
        "__tests__",
        "__mocks__",
        "e2e",
        "cypress",
        "testing",
    ];
    if parts.iter().any(|part| directories.contains(part)) {
        return true;
    }
    match syntax {
        Syntax::Python => {
            let stem = file.trim_end_matches(".py");
            stem.starts_with("test_") || stem.ends_with("_test") || stem == "conftest"
        }
        Syntax::Script => [".test.", ".spec.", ".stories.", ".e2e."]
            .iter()
            .any(|mark| file.contains(mark)),
        Syntax::Kotlin | Syntax::Java => unreachable!("the two languages returned above"),
    }
}
```

```rust
/// Whether a Gradle source set holds tests: `test`, `androidTest`, `testFixtures`.
pub fn is_test_source_set(set: &str) -> bool {
    set == "androidTest" || set.starts_with("test")
}

fn is_test_module(syntax: Syntax, name: &str) -> bool {
    if matches!(syntax, Syntax::Kotlin | Syntax::Java) {
        return false;
    }
    // ... the function as it is.
```

`mark_methods` decides from the symbol's kind for the two languages. The last arm of the `match self.syntax` inside it:

```rust
                Syntax::Kotlin | Syntax::Java => !matches!(
                    self.kinds.get(self.symbol_of[id]),
                    Some(&(CONSTRUCTOR | STATIC_METHOD))
                ),
```

Its doc comment now says what the arm does:

```rust
    /// Marks the methods that take an instance: in Python those with a
    /// `self` parameter, in TypeScript those of a class not written `static`,
    /// in Kotlin and Java any but a constructor or a static method.
```

The head of `mod.rs` names the two languages too:

```rust
//! A Python, TypeScript, JavaScript, Kotlin or Java project's SCIP index, and its files'
//! text, turned into the plain model the lints read. The project is the
//! model's one package; its modules are its packages and files, as the
//! language names them: `app.store.table` for `app/store/table.py`,
//! `store::table` for `src/store/table.ts`, and the package's parts for
//! Kotlin and Java, `org.example.index`. In Python, TypeScript and JavaScript
//! a leading `src` is no level, and `__init__.py` and `index.ts` are their
//! directory's module, as `mod.rs` is.
```

- [x] **Step 5: Teach the token reader the two languages**

In `src/model/from_scip/text.rs`:

New constants after `SCRIPT_SCALARS`:

```rust
const JVM_SCALARS: [&str; 23] = [
    "int", "long", "short", "byte", "double", "float", "boolean", "char", "String", "Integer",
    "Long", "Short", "Byte", "Double", "Float", "Boolean", "Character", "Int", "Char", "UInt",
    "ULong", "UShort", "UByte",
];

/// Longest first, so that `>>>=` is one token and `==` is never two `=`.
const JVM_PUNCTUATION: [&str; 33] = [
    ">>>=", "===", "!==", ">>>", "<<=", ">>=", "&&=", "||=", "==", "!=", "<=", ">=", "&&", "||",
    "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "->", "::", "?:", "?.", "...",
    "..<", "..", "<<", ">>",
];
```

`imports` gets its arm and its function:

```rust
            let found = match self.syntax {
                Syntax::Python => self.python_import(at),
                Syntax::Script => self.script_import(at),
                Syntax::Kotlin | Syntax::Java => self.jvm_import(at),
            };
```

```rust
    /// The first and last token of the `import` that starts at `at`: to its
    /// `;`, or to the end of its line where Kotlin writes none.
    fn jvm_import(&self, at: usize) -> Option<(usize, usize)> {
        let statement_start = at == 0
            || self.is(at - 1, ";")
            || self.is(at - 1, "}")
            || self.line(self.tokens[at - 1].start) < self.line(self.tokens[at].start);
        if !statement_start || !self.is(at, "import") {
            return None;
        }
        let stop = (at + 1..self.tokens.len())
            .find(|&i| {
                self.is(i, ";")
                    || self.line(self.tokens[i - 1].start) < self.line(self.tokens[i].start)
            })
            .unwrap_or(self.tokens.len());
        // The `;` is part of the import; the next line is not.
        let end = if self.tokens.get(stop).is_some_and(|_| self.is(stop, ";")) {
            stop
        } else {
            stop - 1
        };
        Some((at, end))
    }
```

In `declared`, the list of scalars:

```rust
            let scalars: &[&str] = match self.syntax {
                Syntax::Python => &PYTHON_SCALARS,
                Syntax::Script => &SCRIPT_SCALARS,
                Syntax::Kotlin | Syntax::Java => &JVM_SCALARS,
            };
```

In `declared`, a declaration that ends with its line ends there in the two languages too, as a TypeScript one does: Kotlin writes no `;` after `const val MOST = 16`.

```rust
                    || (matches!(self.syntax, Syntax::Script | Syntax::Kotlin | Syntax::Java)
                        && self.line(token.start) > line)))
```

In `body`, the brace arm serves the two languages, whose bodies are `{ .. }` and whose arrow is `->`, never `=>`:

```rust
            Syntax::Script | Syntax::Kotlin | Syntax::Java => {
```

`quoted` takes whether the language writes strings of three quotes, which is Python's, Kotlin's and Java's:

```rust
fn quoted(rest: &str, quote: usize, triple: bool) -> usize {
    let bytes = rest.as_bytes();
    let mark = bytes[quote];
    let triple = triple
        && bytes.get(quote + 1) == Some(&mark)
        && bytes.get(quote + 2) == Some(&mark);
    // ... the rest of the function as it is.
```

Its doc comment names all three languages now, in place of `triple-quoted in Python`:

```rust
/// The length of the string at `rest`, its quote at `quote`: triple-quoted
/// where the language writes strings of three quotes, or ending at its line's
/// end if it is never closed.
```

The reader's first lines:

```rust
fn read(text: &str, syntax: Syntax) -> Vec<Token> {
    let bytes = text.as_bytes();
    let mut tokens: Vec<Token> = Vec::new();
    let mut depth = 0usize;
    let mut at = 0;
    let python = syntax == Syntax::Python;
    let jvm = matches!(syntax, Syntax::Kotlin | Syntax::Java);
    // Python, Kotlin and Java write strings of three quotes: a text block, a raw string.
    let triple = python || jvm;
```

and these arms in place of the ones they name:

```rust
            _ if !python && rest.starts_with("/*") => {
                (None, block_comment(rest, syntax == Syntax::Kotlin))
            }
            b'"' | b'\'' => (Some(Kind::Literal), quoted(rest, 0, triple)),
            b'`' if !python && !jvm => (Some(Kind::Literal), template(rest)),
            // Kotlin's `` `a name with spaces` `` is one identifier.
            b'`' if jvm => (Some(Kind::Ident), rest[1..].find('`').map_or(1, |end| end + 2)),
            b'/' if !python && !jvm && regex_allowed(text, &tokens) => match regex(rest) {
                Some(length) => (Some(Kind::Literal), length),
                None => (Some(Kind::Punct), 1),
            },
            b'0'..=b'9' => (Some(Kind::Literal), number(rest, jvm)),
```

The punctuation at the end of the reader:

```rust
                let punctuation: &[&str] = match syntax {
                    Syntax::Python => &PYTHON_PUNCTUATION,
                    Syntax::Script => &SCRIPT_PUNCTUATION,
                    Syntax::Kotlin | Syntax::Java => &JVM_PUNCTUATION,
                };
```

And a new function after it, for Kotlin's nested comments:

```rust
/// The length of the block comment at `rest`, `/*` to its `*/`. Kotlin's
/// comments nest: `/* /* .. */ */` is one comment.
fn block_comment(rest: &str, nested: bool) -> usize {
    let (mut at, mut depth) = (2usize, 1usize);
    while at < rest.len() && depth > 0 {
        if rest[at..].starts_with("*/") {
            depth -= 1;
            at += 2;
        } else if nested && rest[at..].starts_with("/*") {
            depth += 1;
            at += 2;
        } else {
            at += rest[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
    at
}
```

The head of `text.rs` names the two languages, and so does the comment above `imports`:

```rust
//! What the index leaves out of a Python, TypeScript, JavaScript, Kotlin or Java file, read
//! from its tokens: which names are in `import` statements, what code does
//! with a field it names, whether a field's declared type or first value is a
//! scalar, and what a method's body is when it only hands out or overwrites a
//! field. Comments are left out; a string, f-string or template literal is
//! one token, so a name inside one is only read.
```

```rust
    /// Where each import is, by byte offsets: Python's `import` and `from`
    /// statements; `import ... from "m"`, `export ... from "m"`, `export { .. }`
    /// and `const x = require("m")`; Kotlin's and Java's `import`.
```

A Kotlin range is written `0..n`, with no space, so a number ends where it begins:

```rust
/// The length of the number at `rest`. Kotlin writes a range `0..n` with no
/// space. The two languages read numbers by this one path, so there the number
/// ends at the first `..`, and `n` is read.
fn number(rest: &str, range: bool) -> usize {
    let length = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
        .unwrap_or(rest.len());
    if range {
        rest[..length].find("..").unwrap_or(length)
    } else {
        length
    }
}
```

- [x] **Step 6: Run the tests**

Run: `cargo test --release -- from_scip 2>&1 | tail -30`
Expected: PASS, with the ten new tests among them. If the compiler lists a `match` that is not exhaustive, it is one of the arms above that was missed; the error names the line.

- [x] **Step 7: Build once, so that `Cargo.lock` lists the grammars, then commit**

```bash
cargo build --release 2>&1 | tail -3
cargo fmt
cargo test --release --no-fail-fast 2>&1 | tail -5
git add Cargo.toml Cargo.lock src/model
git commit -m "Read Kotlin and Java text in the model"
```

Expected: the first build compiles two grammars in C; every test passes, the existing ones unchanged, except `tests/end_to_end.rs` for want of `rust-analyzer`. Clippy with `-D warnings` names `Syntax::of` and `Syntax::Java` as unused after this task; Task 1.2 uses both. Cargo also warns that the three tree-sitter crates are unused dependencies, until Task 1.4 uses `tree-sitter` and the Kotlin grammar, and Task 1.5 the Java grammar; those three warnings are cargo's, not clippy's, and apart from them nothing may be reported after any task.

### Task 1.2: The decoder reads a document's language

**Files:**
- Modify: `src/scip/mod.rs`
- Modify: `src/model/from_scip/mod.rs`

- [x] **Step 1: Write the failing test**

In `mod tests` in `src/scip/mod.rs`:

```rust
    #[test]
    fn a_documents_language_is_read() {
        // An index with one document: relative_path "a.kt" (field 1), language "kotlin" (field 4).
        let bytes = [
            0x12, 14, 0x0A, 4, b'a', b'.', b'k', b't', 0x22, 6, b'k', b'o', b't', b'l', b'i', b'n',
        ];
        let index = read(&bytes).unwrap();
        assert_eq!(index.documents.len(), 1);
        assert_eq!(index.documents[0].path, "a.kt");
        assert_eq!(index.documents[0].language, Some("kotlin"));
        assert!(index.documents[0].occurrences.is_empty());
    }
```

- [x] **Step 2: Run it to see it fail**

Run: `cargo test --release -- scip:: 2>&1 | tail -15`
Expected: FAIL, `error[E0609]: no field `language` on type `Document``.

- [x] **Step 3: Read the field**

In `src/scip/mod.rs`:

```rust
const DOCUMENT_LANGUAGE: u32 = 4;
```

```rust
pub struct Document<'a> {
    /// Relative to the indexed workspace's root, `/`-separated on every
    /// platform: see [`with_slashes`].
    pub path: Cow<'a, str>,
    /// What the index says the file is written in, when it says.
    pub language: Option<&'a str>,
    pub occurrences: Vec<Occurrence<'a>>,
    /// What the document says about each symbol it defines.
    pub symbols: Vec<SymbolInformation<'a>>,
}
```

In `document`: `let mut language = None;` with the other locals, the arm

```rust
            (DOCUMENT_LANGUAGE, value) => language = Some(protobuf::string(value)?),
```

and `language,` in the `Document` it returns.

Now that a document says what it is written in, `build` in `src/model/from_scip/mod.rs` keeps the header of its loop over the documents and gains one line. A document the index names a language of reads its own syntax:

```rust
    for (document, module) in documents.into_iter().zip(modules) {
        // A document the index names a language of reads its own syntax.
        let syntax = document.language.and_then(Syntax::of).unwrap_or(syntax);
        let text = Text::new(read(&document.path)?, syntax);
        builder.add_document(document, module, text, prefix);
    }
```

- [x] **Step 4: Run the tests and commit**

Run: `cargo test --release --no-fail-fast 2>&1 | tail -12`
Expected: PASS, except `tests/end_to_end.rs` for want of `rust-analyzer`. Clippy with `-D warnings` is silent again.

```bash
cargo fmt
git add src/scip src/model
git commit -m "Read the language a SCIP document says it is written in"
```

### Task 1.3: The SCIP writer

**Files:**
- Create: `src/languages/tree/mod.rs`
- Create: `src/languages/tree/scip.rs`
- Modify: `src/languages/mod.rs`

- [x] **Step 1: Create the module with the failing test**

Create `src/languages/tree/mod.rs`:

```rust
//! The Kotlin and Java front end: tree-sitter reads every file, a symbol
//! table of the whole build is built from what the files declare, each name
//! the code writes is resolved against it or left alone, and the result is
//! written as a SCIP index for `model::from_scip`, as scip-python's is.
//! Nothing here runs a program or reads a file: the callers bring the texts.

mod scip;
```

Add `mod tree;` next to `mod detect;` in `src/languages/mod.rs`.

Create `src/languages/tree/scip.rs` with the test only:

```rust
//! The wire format of a SCIP index as far as the model reads it: the mirror
//! image of `crate::scip`, written by hand as the decoder is. The field
//! numbers are `scip.proto`'s.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_what_the_decoder_reads() {
        let documents = [Document {
            path: "src/main/kotlin/net/Socket.kt".to_owned(),
            language: "kotlin",
            occurrences: vec![
                Occurrence {
                    range: [0, 8, 0, 11],
                    symbol: "deslop-jvm kotlin net 0 `net`/".to_owned(),
                    definition: true,
                    enclosing: None,
                },
                Occurrence {
                    range: [2, 6, 2, 12],
                    symbol: "deslop-jvm kotlin net 0 `net`/Socket#`listen`().".to_owned(),
                    definition: true,
                    enclosing: Some([2, 0, 4, 1]),
                },
                Occurrence {
                    range: [300, 260, 300, 272],
                    symbol: "deslop-jvm kotlin net 0 `net`/Stream#".to_owned(),
                    definition: false,
                    enclosing: None,
                },
            ],
            symbols: vec![
                ("deslop-jvm kotlin net 0 `net`/Socket#`listen`().".to_owned(), 17),
                ("deslop-jvm kotlin net 0 `net`/Socket#`listen`().".to_owned(), 17),
            ],
        }];
        let bytes = index(&documents);
        let read = crate::scip::read(&bytes).unwrap();
        assert_eq!(read.documents.len(), 1);
        let document = &read.documents[0];
        assert_eq!(document.path, "src/main/kotlin/net/Socket.kt");
        assert_eq!(document.language, Some("kotlin"));
        assert_eq!(document.occurrences.len(), 3);
        assert!(document.occurrences[0].definition);
        let first = document.occurrences[0].range;
        assert_eq!((first.start.line, first.start.column, first.end.column), (0, 8, 11));
        let second = &document.occurrences[1];
        assert_eq!((second.range.start.line, second.range.end.column), (2, 12));
        assert_eq!(second.enclosing.map(|whole| (whole.start.line, whole.end.line)), Some((2, 4)));
        assert!(!document.occurrences[2].definition);
        // A line and a column past 255 take more than one byte of varint.
        let third = document.occurrences[2].range;
        assert_eq!(
            (third.start.line, third.start.column, third.end.column),
            (300, 260, 272)
        );
        // A symbol defined twice is written once.
        assert_eq!(document.symbols.len(), 1);
        assert_eq!(document.symbols[0].kind, 17);
        let symbol = crate::scip::Symbol::parse(second.symbol).unwrap().unwrap();
        assert_eq!(symbol.item_name(), "Socket::listen");
    }
}
```

- [x] **Step 2: Run it to see it fail**

Run: `cargo test --release -- tree::scip 2>&1 | tail -15`
Expected: FAIL, `cannot find type `Document``, and the same for `Occurrence` and `index`: the test is written before they are.

- [x] **Step 3: Write the writer**

Above the test module in `src/languages/tree/scip.rs`:

```rust
/// A document of the index. Its text is not written: the model reads the file.
pub struct Document {
    pub path: String,
    pub language: &'static str,
    pub occurrences: Vec<Occurrence>,
    /// Each symbol the document defines, with its `scip.proto` kind.
    pub symbols: Vec<(String, u64)>,
}

pub struct Occurrence {
    /// `[start line, start column, end line, end column]`, columns in UTF-16 code units.
    pub range: [u32; 4],
    pub symbol: String,
    pub definition: bool,
    /// For a definition: the whole item, body included.
    pub enclosing: Option<[u32; 4]>,
}

const DOCUMENTS: u32 = 2;
const RELATIVE_PATH: u32 = 1;
const OCCURRENCES: u32 = 2;
const SYMBOLS: u32 = 3;
const LANGUAGE: u32 = 4;
const RANGE: u32 = 1;
const SYMBOL: u32 = 2;
const SYMBOL_ROLES: u32 = 3;
const ENCLOSING_RANGE: u32 = 7;
const DEFINITION: u64 = 1;
const INFORMATION_SYMBOL: u32 = 1;
const INFORMATION_KIND: u32 = 5;

/// The index of `documents`, in the byte order the decoder reads.
pub fn index(documents: &[Document]) -> Vec<u8> {
    let mut out = Vec::new();
    for document in documents {
        let mut written = Vec::new();
        bytes(&mut written, RELATIVE_PATH, document.path.as_bytes());
        bytes(&mut written, LANGUAGE, document.language.as_bytes());
        for occurrence in &document.occurrences {
            let mut inner = Vec::new();
            integers(&mut inner, RANGE, &occurrence.range);
            bytes(&mut inner, SYMBOL, occurrence.symbol.as_bytes());
            if occurrence.definition {
                varint(&mut inner, SYMBOL_ROLES, DEFINITION);
            }
            if let Some(enclosing) = occurrence.enclosing {
                integers(&mut inner, ENCLOSING_RANGE, &enclosing);
            }
            message(&mut written, OCCURRENCES, &inner);
        }
        let mut symbols: Vec<&(String, u64)> = document.symbols.iter().collect();
        symbols.sort_by(|a, b| a.0.cmp(&b.0));
        symbols.dedup_by(|a, b| a.0 == b.0);
        for (symbol, kind) in symbols {
            let mut inner = Vec::new();
            bytes(&mut inner, INFORMATION_SYMBOL, symbol.as_bytes());
            varint(&mut inner, INFORMATION_KIND, *kind);
            message(&mut written, SYMBOLS, &inner);
        }
        message(&mut out, DOCUMENTS, &written);
    }
    out
}

fn key(number: u32, wire: u8) -> u8 {
    ((number << 3) | u32::from(wire)) as u8
}

fn push_varint(mut value: u64, out: &mut Vec<u8>) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn varint(out: &mut Vec<u8>, number: u32, value: u64) {
    out.push(key(number, 0));
    push_varint(value, out);
}

fn bytes(out: &mut Vec<u8>, number: u32, value: &[u8]) {
    out.push(key(number, 2));
    push_varint(value.len() as u64, out);
    out.extend_from_slice(value);
}

fn message(out: &mut Vec<u8>, number: u32, value: &[u8]) {
    bytes(out, number, value);
}

fn integers(out: &mut Vec<u8>, number: u32, values: &[u32; 4]) {
    let mut packed = Vec::new();
    for value in values {
        push_varint(u64::from(*value), &mut packed);
    }
    bytes(out, number, &packed);
}
```

- [x] **Step 4: Run the test and commit**

Run: `cargo test --release -- tree::scip 2>&1 | tail -15`
Expected: PASS.

```bash
cargo fmt
cargo test --release --no-fail-fast 2>&1 | tail -5
git add src/languages
git commit -m "Write SCIP indexes for the Kotlin and Java front end"
```

Expected: every test passes. Do not run clippy with `-D warnings` yet: `Document`, `Occurrence` and `index` are unused until Task 1.7, and the compiler says so.

### Task 1.4: What a file says, and the Kotlin walker

A walker turns one tree into `Facts`: the package, the declarations, the imports, and every name the code writes. It resolves nothing.

Kotlin's default imports (`kotlin.*`, `kotlin.collections.*` and the rest) are no candidates, as the spec lists them among the scopes. They never change a result: Kotlin looks at them last, so a symbol of the build that is the only candidate wins over them in Kotlin too, and where two of the build's symbols compete the name is left alone either way.

**Files:**
- Modify: `src/languages/tree/mod.rs`
- Create: `src/languages/tree/kotlin.rs`

- [x] **Step 1: Write the failing tests**

Add to `src/languages/tree/mod.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_are_counted_in_utf16_code_units_and_lines_from_zero() {
        let lines = Lines::new("val café = 1\nval 😀 = 2\n");
        // `1` is at byte 12 and column 11: `é` is two bytes and one unit.
        assert_eq!(lines.range(12, 13), [0, 11, 0, 12]);
        // `2` is at byte 25 and column 9: `😀` is four bytes and two units.
        assert_eq!(lines.range(25, 26), [1, 9, 1, 10]);
    }
}
```

Create `src/languages/tree/kotlin.rs` with the tests only:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn facts(text: &str) -> Facts {
        let lines = Lines::new(text);
        let grammar: tree_sitter::Language = tree_sitter_kotlin_ng::LANGUAGE.into();
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&grammar).unwrap();
        read(text, &parser.parse(text, None).unwrap(), &lines)
    }

    fn names(facts: &Facts) -> Vec<String> {
        facts
            .uses
            .iter()
            .map(|use_| {
                use_.path
                    .iter()
                    .map(|(name, _)| name.as_str())
                    .collect::<Vec<_>>()
                    .join(".")
            })
            .collect()
    }

    fn declared(facts: &Facts) -> Vec<(String, Kind)> {
        facts
            .declarations
            .iter()
            .map(|declaration| (declaration.path.join("::"), declaration.kind))
            .collect()
    }

    #[test]
    fn a_file_declares_its_types_methods_constants_and_enum_entries() {
        let facts = facts(
            "package net.queue\n\nconst val MOST = 16\n\nenum class State { IDLE, PAID }\n\nclass Queue(private val limit: Int) {\n    companion object {\n        fun of(limit: Int): Queue = Queue(limit)\n    }\n\n    constructor() : this(0)\n\n    fun push(task: Int): Boolean = task < limit\n}\n\nfun listen(limit: Int): Queue = Queue.of(limit)\n",
        );
        assert_eq!(
            facts.package.as_ref().map(|(name, _)| name.as_str()),
            Some("net.queue")
        );
        // Where the package's name is written.
        assert_eq!(
            facts.package.as_ref().map(|(_, range)| *range),
            Some([0, 8, 0, 17])
        );
        assert_eq!(facts.errors, 0);
        assert_eq!(
            declared(&facts),
            [
                ("MOST".to_owned(), Kind::Constant),
                ("State".to_owned(), Kind::Enum),
                ("State::IDLE".to_owned(), Kind::EnumMember),
                ("State::PAID".to_owned(), Kind::EnumMember),
                ("Queue".to_owned(), Kind::Class),
                ("Queue::Companion".to_owned(), Kind::Class),
                ("Queue::Companion::of".to_owned(), Kind::StaticMethod),
                ("Queue::<constructor>".to_owned(), Kind::Constructor),
                ("Queue::push".to_owned(), Kind::Method),
                ("listen".to_owned(), Kind::Function),
            ]
        );
        assert!(facts.declarations[5].companion);
        // Where a name is written, and the whole declaration: `const val MOST = 16` is line 2.
        let most = &facts.declarations[0];
        assert_eq!((most.name, most.whole), ([2, 10, 2, 14], [2, 0, 2, 19]));
        // A declaration over lines, from its keyword to its brace; and a method with a body of one line.
        let companion = &facts.declarations[5];
        assert_eq!(
            (companion.name, companion.whole),
            ([7, 4, 7, 13], [7, 4, 9, 5])
        );
        let push = &facts.declarations[8];
        assert_eq!((push.name, push.whole), ([13, 8, 13, 12], [13, 4, 13, 47]));
    }

    #[test]
    fn names_are_uses_and_declarations_are_not() {
        let facts = facts(
            "package net.app\n\nimport net.queue.Queue\nimport net.util.*\nimport net.log.Log as L\n\nclass App(val queue: Queue) {\n    fun run(task: Int) {\n        val copy = queue\n        Config(size = 1)\n        L.info(task)\n        State.IDLE\n        this.hashCode()\n        Queue::class\n        emptyList<String>()\n        runtime.Limit.MAX\n    }\n}\n",
        );
        // `size`, the name of an argument, is no use. A navigation of two steps is one use.
        assert_eq!(
            names(&facts),
            [
                "Queue",
                "Config",
                "L.info",
                "State.IDLE",
                "hashCode",
                "Queue",
                "emptyList",
                "runtime.Limit.MAX"
            ]
        );
        assert_eq!(
            facts.imports,
            [
                Import::Named {
                    name: "Queue".to_owned(),
                    target: parts("net.queue.Queue")
                },
                Import::Star {
                    target: parts("net.util")
                },
                Import::Named {
                    name: "L".to_owned(),
                    target: parts("net.log.Log")
                },
            ]
        );
        // Where a used name is written, in which types, and that it is no member: `Config` is on line 9.
        let config = &facts.uses[1];
        assert_eq!(config.path, [("Config".to_owned(), [9, 8, 9, 14])]);
        assert!(!config.member);
        assert_eq!(config.enclosing, ["App"]);
        // `this.hashCode()`: a member of the class it is written in.
        let own = facts
            .uses
            .iter()
            .find(|use_| use_.path[0].0 == "hashCode")
            .unwrap();
        assert!(own.member);
        assert_eq!(own.enclosing, ["App"]);
    }

    #[test]
    fn parameters_and_local_variables_are_not_uses() {
        let facts = facts(
            "package p\n\nfun f(limit: Int): Int {\n    val room = limit < 10\n    list.forEach { item -> feed(item) }\n    list.map { it + 1 }\n    return room\n}\n",
        );
        assert_eq!(names(&facts), ["list.forEach", "feed", "list.map"]);
    }

    #[test]
    fn a_file_that_does_not_parse_still_gives_what_did() {
        let facts =
            facts("package p\n\nclass Broken {\n    val x: Int = ;\n    fun ok(): Int = 1\n}\n");
        assert!(facts.errors >= 1, "{}", facts.errors);
        assert_eq!(
            declared(&facts),
            [
                ("Broken".to_owned(), Kind::Class),
                ("Broken::ok".to_owned(), Kind::Method)
            ]
        );
    }

    #[test]
    fn a_const_is_declared_and_no_other_property_is() {
        let facts = facts(
            "package p\n\nval version = 1\nconst val MOST = 16\n\nclass Holder {\n    companion object {\n        const val LEAST = 1\n        const val NAME = \"a\" + \"b\"\n    }\n\n    val limit = 16\n}\n",
        );
        // A const of a class is declared only when its value is one literal.
        assert_eq!(
            declared(&facts),
            [
                ("MOST".to_owned(), Kind::Constant),
                ("Holder".to_owned(), Kind::Class),
                ("Holder::Companion".to_owned(), Kind::Class),
                ("Holder::Companion::LEAST".to_owned(), Kind::Constant),
            ]
        );
    }

    #[test]
    fn a_type_alias_name_a_type_parameter_a_caught_error_and_a_lambda_s_parameter_name_no_item() {
        let facts = facts(
            "package p\n\ntypealias Table<K, V> = Map<K, V>\n\nval plain = listOf(1).map { item -> item.toString() }\n\nval safe = try {\n    load()\n} catch (e: Exception) {\n    e.message\n}\n\nclass Holder {\n    init {\n        try {\n            start()\n        } catch (e: Exception) {\n            e.message\n        }\n    }\n}\n\nfun run() {\n    try {\n        close()\n    } catch (e: Exception) {\n        e.message\n    }\n}\n",
        );
        // A lambda, a `try` or an `init` block outside every function keeps the names of its own.
        assert_eq!(
            names(&facts),
            [
                "Map",
                "K",
                "V",
                "listOf",
                "load",
                "Exception",
                "start",
                "Exception",
                "close",
                "Exception"
            ]
        );
    }

    #[test]
    fn a_member_of_a_call_or_of_super_is_left_alone_and_its_base_is_read() {
        let facts = facts(
            "fun g() {\n    val one = foo().bar\n    val two = super.toString()\n    val three = this@Outer.method()\n    val four = p?.q.c\n}\n",
        );
        assert_eq!(names(&facts), ["foo", "method", "p.q.c"]);
    }

    #[test]
    fn the_words_null_true_false_and_unit_name_no_item() {
        let facts = facts(
            "fun f(): Unit {\n    val none = null\n    val yes = true\n    val no = false\n    return Unit\n}\n",
        );
        assert!(names(&facts).is_empty(), "{:?}", names(&facts));
    }

    fn parts(dotted: &str) -> Vec<String> {
        dotted.split('.').map(str::to_owned).collect()
    }
}
```


- [x] **Step 2: Run them to see them fail**

Run: `cargo test --release -- tree::tests 2>&1 | tail -15`
Expected: FAIL, `cannot find type `Lines``. The Kotlin tests are not compiled yet: `kotlin.rs` is not part of the crate until Step 5.

- [x] **Step 3: Write the facts and the line table**

In `src/languages/tree/mod.rs`, under `mod scip;`:

```rust
/// Raised whenever the resolver or a grammar changes, so that a changed
/// front end never reads an old index.
pub const FRONT_END_VERSION: u32 = 1;

/// Zero-based line and column, columns in UTF-16 code units as SCIP writes
/// them: `[start line, start column, end line, end column]`.
pub type Range = [u32; 4];

/// What a declared item is, in `scip.proto`'s numbering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Class,
    Enum,
    EnumMember,
    Method,
    /// A static method, and a method of an `object` or `companion object`.
    StaticMethod,
    Constructor,
    Function,
    Constant,
}

impl Kind {
    /// Its number in `scip.proto`.
    pub fn number(self) -> u64 {
        match self {
            Kind::Class => 7,
            Kind::Constant => 8,
            Kind::Constructor => 9,
            Kind::Enum => 11,
            Kind::EnumMember => 12,
            Kind::Function => 17,
            Kind::Method => 26,
            Kind::StaticMethod => 80,
        }
    }

    /// Whether it has members that a name written after it can stand for.
    pub fn is_type(self) -> bool {
        matches!(self, Kind::Class | Kind::Enum)
    }
}

/// What one file declares, imports and names.
#[derive(Debug, Default, PartialEq)]
pub struct Facts {
    /// The package it declares, and where its name is written.
    pub package: Option<(String, Range)>,
    pub declarations: Vec<Declaration>,
    pub imports: Vec<Import>,
    pub uses: Vec<Use>,
    /// The error and missing nodes of its tree.
    pub errors: usize,
}

#[derive(Debug, PartialEq)]
pub struct Declaration {
    /// Its names from the package: `["RunQueue", "push"]`.
    pub path: Vec<String>,
    pub kind: Kind,
    /// Where its name is written.
    pub name: Range,
    /// The whole declaration, body included.
    pub whole: Range,
    /// A `companion object`, whose members the outer class's name reaches too.
    pub companion: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Import {
    /// `import a.b.C`, `import a.b.C as D`, `import static a.b.C.member`.
    Named { name: String, target: Vec<String> },
    /// `import a.b.*`, `import a.b.C.*`.
    Star { target: Vec<String> },
}

#[derive(Debug, PartialEq)]
pub struct Use {
    /// `q.items.add` is `["q", "items", "add"]`, each with where it is written.
    pub path: Vec<(String, Range)>,
    /// Written after `this.`: a member of the class, named on its own.
    pub member: bool,
    /// The types it is written in, from the outermost: `["RunQueue"]`.
    pub enclosing: Vec<String>,
}

/// Every child of `node`, named and unnamed.
pub fn all_children(node: tree_sitter::Node) -> Vec<tree_sitter::Node> {
    node.children(&mut node.walk()).collect()
}

/// The error and missing nodes of the tree at `node`.
pub fn errors(node: tree_sitter::Node) -> usize {
    let mut count = usize::from(node.is_error() || node.is_missing());
    for child in all_children(node) {
        count += errors(child);
    }
    count
}

/// Where each line of a text starts, to give SCIP the lines and the UTF-16
/// columns of a byte range: tree-sitter counts bytes, and the model reads UTF-16.
pub struct Lines<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    pub fn new(text: &'a str) -> Lines<'a> {
        Lines {
            text,
            starts: std::iter::once(0)
                .chain(text.match_indices('\n').map(|(at, _)| at + 1))
                .collect(),
        }
    }

    pub fn range(&self, start: usize, end: usize) -> Range {
        let line = |at: usize| self.starts.partition_point(|&from| from <= at) - 1;
        let column = |at: usize, line: usize| {
            self.text[self.starts[line]..at].chars().map(char::len_utf16).sum::<usize>()
        };
        let (first, last) = (line(start), line(end));
        [
            u32::try_from(first).unwrap_or(u32::MAX),
            u32::try_from(column(start, first)).unwrap_or(u32::MAX),
            u32::try_from(last).unwrap_or(u32::MAX),
            u32::try_from(column(end, last)).unwrap_or(u32::MAX),
        ]
    }
}
```

- [x] **Step 4: Run the line table's test**

Run: `cargo test --release -- tree::tests 2>&1 | tail -15`
Expected: PASS, one test.

- [x] **Step 5: Write the Kotlin walker**

Add `mod kotlin;` under `mod scip;` in `src/languages/tree/mod.rs`. Above the tests in `src/languages/tree/kotlin.rs`:

```rust
//! What a Kotlin file declares, imports and names, read from its tree.
//! Every `identifier` outside a `package` line, an `import` and the names of
//! declarations is a use: a bare name, or the names of `a.b.c` in order.
//! Parameters, local variables and lambda parameters are no uses.

use std::collections::HashSet;

use tree_sitter::Node;

use super::{Declaration, Facts, Import, Kind, Lines, Range, Use, all_children, errors};

/// The types Kotlin names itself, in its default imports. No project declares
/// them, so a use of one is left out before it reaches the resolver.
const BUILTINS: [&str; 16] = [
    "Any", "Boolean", "Byte", "Char", "Double", "Float", "Int", "Long", "Nothing", "Short",
    "String", "UInt", "ULong", "Unit", "UShort", "UByte",
];

/// The words the grammar writes as bare identifiers, which name no item.
const WORDS: [&str; 4] = ["false", "null", "true", "Unit"];

pub fn read<'a>(text: &'a str, tree: &tree_sitter::Tree, lines: &Lines<'a>) -> Facts {
    let root = tree.root_node();
    let mut walker = Walker {
        text,
        lines,
        facts: Facts::default(),
        types: Vec::new(),
        objects: Vec::new(),
        locals: Vec::new(),
    };
    walker.children(root);
    walker.facts.errors = errors(root);
    walker.facts
}

struct Walker<'text, 'lines> {
    text: &'text str,
    lines: &'lines Lines<'text>,
    facts: Facts,
    /// The types the walk is inside, from the outermost.
    types: Vec<String>,
    /// Whether each of them is an `object`, whose methods take no instance.
    objects: Vec<bool>,
    /// For each scope entered, the names its parameters and local variables take.
    locals: Vec<HashSet<String>>,
}

impl<'text, 'lines> Walker<'text, 'lines> {
    fn text(&self, node: Node) -> &'text str {
        let text: &'text str = self.text;
        node.utf8_text(text.as_bytes()).unwrap_or_default()
    }

    fn range(&self, node: Node) -> Range {
        self.lines.range(node.start_byte(), node.end_byte())
    }

    fn named<'n>(&self, node: Node<'n>, kind: &str) -> Option<Node<'n>> {
        all_children(node)
            .into_iter()
            .find(|child| child.is_named() && child.kind() == kind)
    }

    fn first_name<'n>(&self, node: Node<'n>) -> Option<Node<'n>> {
        all_children(node)
            .into_iter()
            .find(|child| child.kind() == "identifier")
    }

    fn children(&mut self, node: Node) {
        self.except(node, &[]);
    }

    /// Visits every child of `node` but those in `skip`.
    fn except<'n>(&mut self, node: Node<'n>, skip: &[Node<'n>]) {
        for child in all_children(node) {
            if !skip.iter().any(|skipped| skipped.id() == child.id()) {
                self.visit(child);
            }
        }
    }

    /// Whether `node` has a modifier of `kind` that reads `word`: `enum`, `const`.
    fn modifier(&self, node: Node, kind: &str, word: &str) -> bool {
        self.named(node, "modifiers").is_some_and(|modifiers| {
            all_children(modifiers)
                .into_iter()
                .any(|modifier| modifier.kind() == kind && self.text(modifier) == word)
        })
    }

    fn declare(&mut self, name: Node, kind: Kind, whole: Node, companion: bool) {
        let written = self.range(name);
        self.declare_as(self.text(name), written, kind, self.range(whole), companion);
    }

    /// A declaration called `name`, whose name is written at `written`.
    fn declare_as(
        &mut self,
        name: &str,
        written: Range,
        kind: Kind,
        whole: Range,
        companion: bool,
    ) {
        let mut path = self.types.clone();
        path.push(name.to_owned());
        self.facts.declarations.push(Declaration {
            path,
            kind,
            name: written,
            whole,
            companion,
        });
    }

    fn use_(&mut self, path: Vec<(String, Range)>, member: bool) {
        // A parameter or a local variable of a scope around is no use of an item,
        // nor is a word that only looks like a name.
        if path.is_empty()
            || (path.len() == 1 && WORDS.contains(&path[0].0.as_str()))
            || (!member && self.locals.iter().any(|scope| scope.contains(&path[0].0)))
        {
            return;
        }
        self.facts.uses.push(Use {
            path,
            member,
            enclosing: self.types.clone(),
        });
    }

    fn scope(&mut self, node: Node, locals: HashSet<String>) {
        self.locals.push(locals);
        self.children(node);
        self.locals.pop();
    }

    /// Visits the children of `node` but its names, which stand for nothing:
    /// a parameter's, a type parameter's, a local variable's, a constraint's.
    fn without_names(&mut self, node: Node) {
        let names: Vec<Node> = all_children(node)
            .into_iter()
            .filter(|child| child.kind() == "identifier")
            .collect();
        self.except(node, &names);
    }

    fn visit(&mut self, node: Node) {
        match node.kind() {
            "package_header" => {
                if let Some(name) = self.named(node, "qualified_identifier") {
                    let range = self.range(name);
                    self.facts.package = Some((self.text(name).to_owned(), range));
                }
            }
            "import" => self.import(node),
            "identifier" => {
                let range = self.range(node);
                self.use_(vec![(self.text(node).to_owned(), range)], false);
            }
            "class_declaration" => self.class(node),
            "object_declaration" => self.object(node),
            "companion_object" => self.companion(node),
            "enum_entry" => self.enum_entry(node),
            "function_declaration" | "secondary_constructor" => self.function(node),
            "property_declaration" => self.property(node),
            "navigation_expression" => self.navigation(node),
            "user_type" => self.user_type(node),
            "parameter"
            | "class_parameter"
            | "type_parameter"
            | "type_constraint"
            | "variable_declaration"
            | "type_alias"
            | "catch_block"
            | "setter" => self.without_names(node),
            "label" | "lambda_parameters" => {}
            "value_argument" => {
                // `f(name = ..)`: the name is a parameter's, not an item's. The
                // grammar gives it no field: it is the identifier before `=`.
                let parts = all_children(node);
                let skip: Vec<Node> = parts
                    .windows(2)
                    .find(|pair| pair[0].kind() == "identifier" && pair[1].kind() == "=")
                    .map(|pair| vec![pair[0]])
                    .unwrap_or_default();
                self.except(node, &skip);
            }
            "lambda_literal" => {
                let mut names = HashSet::from(["it".to_owned()]);
                if let Some(parameters) = self.named(node, "lambda_parameters") {
                    self.identifiers(parameters, &mut names);
                }
                self.scope(node, names);
            }
            "anonymous_function" => {
                let locals = self.locals_in(node);
                self.scope(node, locals);
            }
            // An `init { .. }` block: statements of a class's body, with locals of their own.
            "anonymous_initializer" => self.scope(node, self.locals_in(node)),
            _ => self.children(node),
        }
    }

    fn class(&mut self, node: Node) {
        let Some(name) = node.child_by_field_name("name") else {
            return self.children(node);
        };
        let kind = if self.modifier(node, "class_modifier", "enum") {
            Kind::Enum
        } else {
            Kind::Class
        };
        self.declare(name, kind, node, false);
        // The parameters of the primary constructor are named without a
        // qualifier by property initializers and `init` blocks.
        let parameters = self
            .named(node, "primary_constructor")
            .map_or_else(HashSet::new, |constructor| self.locals_in(constructor));
        let skip: Vec<Node> = [Some(name), self.named(node, "type_parameters")]
            .into_iter()
            .flatten()
            .collect();
        self.types.push(self.text(name).to_owned());
        self.objects.push(false);
        self.locals.push(parameters);
        self.except(node, &skip);
        self.locals.pop();
        self.objects.pop();
        self.types.pop();
    }

    fn object(&mut self, node: Node) {
        let Some(name) = node.child_by_field_name("name") else {
            return self.children(node);
        };
        self.declare(name, Kind::Class, node, false);
        let skip = [name];
        self.types.push(self.text(name).to_owned());
        self.objects.push(true);
        self.except(node, &skip);
        self.objects.pop();
        self.types.pop();
    }

    fn companion(&mut self, node: Node) {
        // A companion the code names `Companion` when it has no name of its own.
        let (name, written) = match node.child_by_field_name("name") {
            Some(name) => (self.text(name).to_owned(), name),
            None => ("Companion".to_owned(), node.child(0).unwrap_or(node)),
        };
        self.declare_as(
            &name,
            self.range(written),
            Kind::Class,
            self.range(node),
            true,
        );
        let skip: Vec<Node> = node.child_by_field_name("name").into_iter().collect();
        self.types.push(name);
        self.objects.push(true);
        self.except(node, &skip);
        self.objects.pop();
        self.types.pop();
    }

    fn enum_entry(&mut self, node: Node) {
        let Some(name) = self.first_name(node) else {
            return self.children(node);
        };
        self.declare(name, Kind::EnumMember, node, false);
        let skip = [name];
        self.except(node, &skip);
    }

    fn function(&mut self, node: Node) {
        // A secondary constructor has no name field: the word `constructor` is its name.
        let name = match node.child_by_field_name("name") {
            Some(name) => name,
            None => match all_children(node)
                .into_iter()
                .find(|child| child.kind() == "constructor")
            {
                Some(name) => name,
                None => return self.children(node),
            },
        };
        let kind = match (node.kind(), self.types.last()) {
            ("secondary_constructor", _) => Kind::Constructor,
            (_, None) => Kind::Function,
            (_, Some(_)) if self.objects.last() == Some(&true) => Kind::StaticMethod,
            (_, Some(_)) => Kind::Method,
        };
        match kind {
            // As the spec says, and scip-typescript writes it.
            Kind::Constructor => self.declare_as(
                "<constructor>",
                self.range(name),
                kind,
                self.range(node),
                false,
            ),
            _ => self.declare(name, kind, node, false),
        }
        let skip: Vec<Node> = [Some(name), self.named(node, "type_parameters")]
            .into_iter()
            .flatten()
            .collect();
        let locals = self.locals_in(node);
        self.locals.push(locals);
        self.except(node, &skip);
        self.locals.pop();
    }

    fn property(&mut self, node: Node) {
        // A `const` is a constant: of a class only with a value that is one
        // literal, which the model then knows to be a scalar. Every other
        // property is not declared in this stage.
        if self.modifier(node, "property_modifier", "const")
            && (self.types.is_empty() || self.literal_value(node))
        {
            let name = self
                .named(node, "variable_declaration")
                .and_then(|declaration| self.first_name(declaration));
            if let Some(name) = name {
                self.declare(name, Kind::Constant, node, false);
            }
        }
        // The names are no uses, which `variable_declaration` sees to. The
        // type, the first value, the delegate and the accessors are visited,
        // inside a scope that holds the locals of its value.
        self.scope(node, self.locals_in(node));
    }

    /// Whether the value of the declaration at `node` is one literal: `16`, `"a"`, `true`.
    fn literal_value(&self, node: Node) -> bool {
        let parts = all_children(node);
        parts
            .iter()
            .position(|part| part.kind() == "=")
            .and_then(|at| parts.get(at + 1))
            .is_some_and(|value| {
                matches!(
                    value.kind(),
                    "number_literal"
                        | "float_literal"
                        | "string_literal"
                        | "multiline_string_literal"
                        | "character_literal"
                ) || (value.kind() == "identifier" && matches!(self.text(*value), "true" | "false"))
            })
    }

    fn navigation(&mut self, node: Node) {
        // `a.b.c` is `(a.b).c`; `Foo::class` and `Foo::bar` are navigation too.
        let mut path = Vec::new();
        let mut base = node;
        while base.kind() == "navigation_expression" {
            let parts = all_children(base);
            if parts.len() < 3 {
                break;
            }
            let (left, operator, right) = (parts[0], parts[1], parts[2]);
            let is_class = operator.kind() == "::" && self.text(right) == "class";
            if right.kind() == "identifier" && !is_class {
                path.push((self.text(right).to_owned(), self.range(right)));
            }
            base = left;
        }
        path.reverse();
        match base.kind() {
            "identifier" => {
                path.insert(0, (self.text(base).to_owned(), self.range(base)));
                self.use_(path, false);
            }
            // `this.items`: a member of the class, named on its own.
            "this_expression" if path.len() == 1 => self.use_(path, true),
            // `foo().bar`, `super.bar`, `this.a.b`: the base is visited, the members are left alone.
            _ => self.visit(base),
        }
    }

    fn user_type(&mut self, node: Node) {
        // `net.queue.RunQueue<Stream>`: the path, then what the arguments name.
        let mut path = Vec::new();
        let mut arguments = Vec::new();
        for child in all_children(node) {
            if child.kind() == "identifier" {
                path.push((self.text(child).to_owned(), self.range(child)));
            } else if child.kind() == "type_arguments" {
                arguments.push(child);
            }
        }
        // `Int`, `String`: a type of Kotlin's own, which nothing of the build declares.
        if !(path.len() == 1 && BUILTINS.contains(&path[0].0.as_str())) {
            self.use_(path, false);
        }
        for argument in arguments {
            self.visit(argument);
        }
    }

    fn import(&mut self, node: Node) {
        let Some(target) = self.named(node, "qualified_identifier") else {
            return;
        };
        let segments: Vec<String> = self.text(target).split('.').map(str::to_owned).collect();
        let parts = all_children(node);
        let star = parts.iter().any(|part| part.kind() == "*");
        let alias = parts
            .windows(2)
            .find(|pair| pair[0].kind() == "as")
            .map(|pair| self.text(pair[1]).to_owned());
        let import = if star {
            Import::Star { target: segments }
        } else {
            let name = alias
                .or_else(|| segments.last().cloned())
                .unwrap_or_default();
            Import::Named {
                name,
                target: segments,
            }
        };
        self.facts.imports.push(import);
    }

    /// The names that parameters and local variables take inside `node`: the
    /// first name of every `parameter`, `class_parameter`,
    /// `variable_declaration` and `catch_block`, and every name of a lambda's.
    fn locals_in(&self, node: Node) -> HashSet<String> {
        let mut names = HashSet::new();
        let mut stack = vec![node];
        while let Some(current) = stack.pop() {
            match current.kind() {
                "parameter" | "class_parameter" | "variable_declaration" | "catch_block" => {
                    if let Some(name) = self.first_name(current) {
                        names.insert(self.text(name).to_owned());
                    }
                }
                "lambda_parameters" => self.identifiers(current, &mut names),
                _ => {}
            }
            stack.extend(all_children(current));
        }
        names
    }

    fn identifiers(&self, node: Node, names: &mut HashSet<String>) {
        if node.kind() == "identifier" {
            names.insert(self.text(node).to_owned());
        }
        for child in all_children(node) {
            self.identifiers(child, names);
        }
    }
}
```


- [x] **Step 6: Run the tests**

Run: `cargo test --release -- tree:: 2>&1 | tail -30`
Expected: PASS, sixteen tests: the writer's, the line table's and the Kotlin walker's eight.

The walker's tests are the plan's and were checked by mutation: each rule above has an assertion that fails without it. The `catch_block` arm of `visit` is the one exception: every construct that can hold a `try` now opens a scope whose locals hold the caught name, so that arm changes nothing a test can see. It stays because it is right where no scope is opened, in the body of a getter or a setter.

If a test on names or declarations fails, the tree differs from what the walker expects. Print it: add `eprintln!("{}", tree.root_node().to_sexp())` at the top of `read`, run `cargo test --release -- tree::kotlin -- --nocapture 2>&1 | grep -A40 '^$'`, and compare with `src/node-types.json` of `tree-sitter-kotlin-ng` under `~/.cargo/registry/src/*/`. Fix the node kinds in `visit` and the functions it calls, then remove the `eprintln!`.

- [x] **Step 7: Commit**

```bash
cargo fmt
git add src/languages/tree
git commit -m "Read what a Kotlin file declares, imports and names"
```

### Task 1.5: The Java walker

**Files:**
- Create: `src/languages/tree/java.rs`
- Modify: `src/languages/tree/mod.rs`

- [x] **Step 1: Write the failing tests**

Create `src/languages/tree/java.rs` with the tests only:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn facts(text: &str) -> Facts {
        let lines = Lines::new(text);
        let grammar: tree_sitter::Language = tree_sitter_java::LANGUAGE.into();
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&grammar).unwrap();
        read(text, &parser.parse(text, None).unwrap(), &lines)
    }

    fn names(facts: &Facts) -> Vec<String> {
        facts
            .uses
            .iter()
            .map(|use_| {
                use_.path
                    .iter()
                    .map(|(name, _)| name.as_str())
                    .collect::<Vec<_>>()
                    .join(".")
            })
            .collect()
    }

    fn declared(facts: &Facts) -> Vec<(String, Kind)> {
        facts
            .declarations
            .iter()
            .map(|declaration| (declaration.path.join("::"), declaration.kind))
            .collect()
    }

    #[test]
    fn a_file_declares_its_types_methods_constants_and_enum_entries() {
        let facts = facts(
            "package net.queue;\n\npublic final class Queue {\n    public static final int MOST = 16;\n    private final int limit;\n\n    private Queue(int limit) { this.limit = limit; }\n\n    public static Queue of(int limit) { return new Queue(limit); }\n\n    public boolean push(int task) {\n        return task < limit;\n    }\n}\n\nenum State { IDLE, PAID }\n",
        );
        assert_eq!(
            facts.package.as_ref().map(|(name, _)| name.as_str()),
            Some("net.queue")
        );
        // Where the package's name is written.
        assert_eq!(
            facts.package.as_ref().map(|(_, range)| *range),
            Some([0, 8, 0, 17])
        );
        assert_eq!(facts.errors, 0);
        assert_eq!(
            declared(&facts),
            [
                ("Queue".to_owned(), Kind::Class),
                ("Queue::MOST".to_owned(), Kind::Constant),
                ("Queue::<constructor>".to_owned(), Kind::Constructor),
                ("Queue::of".to_owned(), Kind::StaticMethod),
                ("Queue::push".to_owned(), Kind::Method),
                ("State".to_owned(), Kind::Enum),
                ("State::IDLE".to_owned(), Kind::EnumMember),
                ("State::PAID".to_owned(), Kind::EnumMember),
            ]
        );
        // Where a name is written, and the whole declaration, to its `;`: `public static final int MOST = 16;` is line 3.
        let most = &facts.declarations[1];
        assert_eq!((most.name, most.whole), ([3, 28, 3, 32], [3, 4, 3, 38]));
        // A constructor's name is its class's name; a method over lines ends at its brace.
        let made = &facts.declarations[2];
        assert_eq!((made.name, made.whole), ([6, 12, 6, 17], [6, 4, 6, 52]));
        let push = &facts.declarations[4];
        assert_eq!((push.name, push.whole), ([10, 19, 10, 23], [10, 4, 12, 5]));
    }

    #[test]
    fn names_are_uses_and_declarations_are_not() {
        let facts = facts(
            "package net.app;\n\nimport java.util.List;\nimport static net.queue.Queue.MOST;\nimport net.util.*;\n\nclass App {\n    int limit;\n\n    void run(List<String> names) {\n        for (String name : names) { System.out.println(name); }\n        int room = MOST - 1;\n        int copy = limit;\n        this.hashCode();\n        close(limit);\n        new net.queue.Queue();\n    }\n\n    @SuppressWarnings(value = \"c\")\n    void later() {\n        try (Socket s = open()) { s.close(); } catch (IOException e) { e.getMessage(); }\n        if (obj instanceof String text) { print(text); }\n        list.forEach(item -> print(item));\n        retry: for (;;) { break retry; }\n    }\n\n    static {\n        for (String each : ALL) { log(each); }\n    }\n\n    {\n        int n = 1;\n        log(n);\n    }\n\n    void refs() {\n        list.removeIf(Item::name);\n        Runnable r = this::work;\n        Supplier<ArrayList<String>> m = ArrayList::new;\n        var txt = \"a\";\n    }\n\n    void work() {}\n}\n",
        );
        // What a call on its own name takes, and a value that is one bare name, are uses. The name of a resource, of an `instanceof` binding, of a lambda's parameter, of an annotation's key and of a label are not.
        assert_eq!(
            names(&facts),
            [
                "List",
                "String",
                "String",
                "System.out.println",
                "MOST",
                "limit",
                "hashCode",
                "close",
                "limit",
                "net.queue.Queue",
                "SuppressWarnings",
                "Socket",
                "open",
                "IOException",
                "obj",
                "String",
                "print",
                "list.forEach",
                "print",
                "String",
                "ALL",
                "log",
                "log",
                "list.removeIf",
                "Item.name",
                "Runnable",
                "work",
                "Supplier",
                "ArrayList",
                "String",
                "ArrayList"
            ]
        );
        // Where a used name is written, in which types, and that it is no member: `limit`, the value of `copy`, is on line 12.
        let copy = &facts.uses[5];
        assert_eq!(copy.path, [("limit".to_owned(), [12, 19, 12, 24])]);
        assert!(!copy.member);
        assert_eq!(copy.enclosing, ["App"]);
        // `this.hashCode()`: a member of the class it is written in.
        let own = facts
            .uses
            .iter()
            .find(|use_| use_.path[0].0 == "hashCode")
            .unwrap();
        assert!(own.member);
        assert_eq!(own.enclosing, ["App"]);
        // `this::work` is a member too.
        let bound = facts
            .uses
            .iter()
            .find(|use_| use_.path[0].0 == "work")
            .unwrap();
        assert!(bound.member);
        assert_eq!(
            facts.imports,
            [
                Import::Named {
                    name: "List".to_owned(),
                    target: parts("java.util.List")
                },
                Import::Named {
                    name: "MOST".to_owned(),
                    target: parts("net.queue.Queue.MOST")
                },
                Import::Star {
                    target: parts("net.util")
                },
            ]
        );
    }

    #[test]
    fn a_file_that_does_not_parse_still_gives_what_did() {
        let facts =
            facts("package p;\n\nclass Broken {\n    int x = ;\n    int ok() { return 1; }\n}\n");
        assert!(facts.errors >= 1, "{}", facts.errors);
        assert_eq!(
            declared(&facts),
            [
                ("Broken".to_owned(), Kind::Class),
                ("Broken::ok".to_owned(), Kind::Method)
            ]
        );
    }

    #[test]
    fn a_static_final_field_of_a_scalar_type_set_to_one_literal_is_a_constant_and_no_other_field_is()
     {
        let facts = facts(
            "package p;\n\nclass C {\n    static final int A = 1, B = 2;\n    static final String S = \"a\" + \"b\";\n    static final Thing T = new Thing();\n    final int f = 1;\n    static int g = 1;\n    static final java.lang.String U = \"u\";\n    public static final long L = 1L;\n}\n\ninterface Api {\n    int MOST = 16;\n    String NAME = make();\n}\n",
        );
        // Twice in one declaration, and once in an interface, where every field is `static final`.
        assert_eq!(
            declared(&facts),
            [
                ("C".to_owned(), Kind::Class),
                ("C::A".to_owned(), Kind::Constant),
                ("C::B".to_owned(), Kind::Constant),
                ("C::U".to_owned(), Kind::Constant),
                ("C::L".to_owned(), Kind::Constant),
                ("Api".to_owned(), Kind::Class),
                ("Api::MOST".to_owned(), Kind::Constant),
            ]
        );
    }

    fn parts(dotted: &str) -> Vec<String> {
        dotted.split('.').map(str::to_owned).collect()
    }
}
```


- [x] **Step 2: Run them to see them fail**

Run: `cargo test --release -- tree::java 2>&1 | tail -15`
Expected: `0 passed; 0 failed` for that filter: the file is not part of the crate yet.

- [x] **Step 3: Write the walker**

Add `mod java;` under `mod kotlin;` in `src/languages/tree/mod.rs`. Above the tests in `src/languages/tree/java.rs`:

```rust
//! What a Java file declares, imports and names, read from its tree.
//! Every `identifier` and `type_identifier` outside a `package` line, an
//! `import` and the names of declarations is a use: a bare name, or the
//! names of `a.b.c` in order. Parameters, local variables and lambda
//! parameters are no uses.

use std::collections::HashSet;

use tree_sitter::Node;

use super::{Declaration, Facts, Import, Kind, Lines, Range, Use, all_children, errors};

pub fn read<'a>(text: &'a str, tree: &tree_sitter::Tree, lines: &Lines<'a>) -> Facts {
    let root = tree.root_node();
    let mut walker = Walker {
        text,
        lines,
        facts: Facts::default(),
        types: Vec::new(),
        locals: Vec::new(),
    };
    walker.children(root);
    walker.facts.errors = errors(root);
    walker.facts
}

struct Walker<'text, 'lines> {
    text: &'text str,
    lines: &'lines Lines<'text>,
    facts: Facts,
    /// The types the walk is inside, from the outermost.
    types: Vec<String>,
    /// For each scope entered, the names its parameters and local variables take.
    locals: Vec<HashSet<String>>,
}

impl<'text, 'lines> Walker<'text, 'lines> {
    fn text(&self, node: Node) -> &'text str {
        let text: &'text str = self.text;
        node.utf8_text(text.as_bytes()).unwrap_or_default()
    }

    fn range(&self, node: Node) -> Range {
        self.lines.range(node.start_byte(), node.end_byte())
    }

    fn first_name<'n>(&self, node: Node<'n>) -> Option<Node<'n>> {
        all_children(node)
            .into_iter()
            .find(|child| child.kind() == "identifier")
    }

    fn children(&mut self, node: Node) {
        self.except(node, &[]);
    }

    fn except<'n>(&mut self, node: Node<'n>, skip: &[Node<'n>]) {
        for child in all_children(node) {
            if !skip.iter().any(|skipped| skipped.id() == child.id()) {
                self.visit(child);
            }
        }
    }

    /// Whether `node` is written with the modifier `word`: `static`, `final`.
    fn has(&self, node: Node, word: &str) -> bool {
        all_children(node)
            .into_iter()
            .find(|child| child.kind() == "modifiers")
            .is_some_and(|modifiers| all_children(modifiers).iter().any(|m| m.kind() == word))
    }

    fn declare(&mut self, name: Node, kind: Kind, whole: Node) {
        let written = self.range(name);
        self.declare_as(self.text(name), written, kind, self.range(whole));
    }

    /// A declaration called `name`, whose name is written at `written`.
    fn declare_as(&mut self, name: &str, written: Range, kind: Kind, whole: Range) {
        let mut path = self.types.clone();
        path.push(name.to_owned());
        self.facts.declarations.push(Declaration {
            path,
            kind,
            name: written,
            whole,
            companion: false,
        });
    }

    fn use_(&mut self, path: Vec<(String, Range)>, member: bool) {
        // A parameter or a local variable of a scope around is no use of an item,
        // nor is `var`, which names a type the compiler finds.
        if path.is_empty()
            || (path.len() == 1 && path[0].0 == "var")
            || (!member && self.locals.iter().any(|scope| scope.contains(&path[0].0)))
        {
            return;
        }
        self.facts.uses.push(Use {
            path,
            member,
            enclosing: self.types.clone(),
        });
    }

    fn scope(&mut self, node: Node, locals: HashSet<String>) {
        self.locals.push(locals);
        self.children(node);
        self.locals.pop();
    }

    /// Visits the children of `node` but its name, which stands for nothing:
    /// a parameter's, a local variable's, a caught error's, a resource's, a
    /// pattern's binding. The rest is read, a value that is one bare name included.
    fn without_names(&mut self, node: Node) {
        let names: Vec<Node> = node.child_by_field_name("name").into_iter().collect();
        self.except(node, &names);
    }

    fn visit(&mut self, node: Node) {
        match node.kind() {
            "package_declaration" => {
                let name = all_children(node)
                    .into_iter()
                    .find(|child| matches!(child.kind(), "identifier" | "scoped_identifier"));
                if let Some(name) = name {
                    let range = self.range(name);
                    self.facts.package = Some((self.text(name).to_owned(), range));
                }
            }
            "import_declaration" => self.import(node),
            "identifier" | "type_identifier" => {
                let range = self.range(node);
                self.use_(vec![(self.text(node).to_owned(), range)], false);
            }
            "class_declaration" | "interface_declaration" | "record_declaration"
            | "annotation_type_declaration" => self.class(node, Kind::Class),
            "enum_declaration" => self.class(node, Kind::Enum),
            "enum_constant" => {
                if let Some(name) = node.child_by_field_name("name") {
                    self.declare(name, Kind::EnumMember, node);
                    let skip = [name];
                    self.except(node, &skip);
                } else {
                    self.children(node);
                }
            }
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => {
                self.function(node)
            }
            "field_declaration" | "constant_declaration" => self.field(node),
            "field_access" | "method_invocation" => self.chain(node),
            "method_reference" => self.reference(node),
            "scoped_type_identifier" => self.scoped_type(node),
            "variable_declarator"
            | "formal_parameter"
            | "catch_formal_parameter"
            | "type_parameter"
            // The name an `instanceof` binds: `obj instanceof String text`.
            | "instanceof_expression"
            | "resource"
            | "annotation_type_element_declaration" => self.without_names(node),
            "inferred_parameters" => {}
            // The label a `break` or a `continue` names is no use.
            "break_statement" | "continue_statement" => {
                let skip: Vec<Node> = all_children(node)
                    .into_iter()
                    .filter(|child| child.kind() == "identifier")
                    .collect();
                self.except(node, &skip);
            }
            "enhanced_for_statement" => self.for_variable(node),
            // A label, or the key of an annotation's argument: a name that is no use.
            "labeled_statement" | "element_value_pair" => {
                let skip: Vec<Node> = all_children(node)
                    .into_iter()
                    .take(1)
                    .filter(|child| child.kind() == "identifier")
                    .collect();
                self.except(node, &skip);
            }
            "lambda_expression" => {
                let locals = self.locals_in(node);
                self.scope(node, locals);
            }
            // An initializer block of a class body, static or not: statements with locals of their own.
            "static_initializer" => self.scope(node, self.locals_in(node)),
            "block" if node.parent().is_some_and(|parent| parent.kind() == "class_body") => {
                self.scope(node, self.locals_in(node))
            }
            _ => self.children(node),
        }
    }

    fn class(&mut self, node: Node, kind: Kind) {
        let Some(name) = node.child_by_field_name("name") else {
            return self.children(node);
        };
        self.declare(name, kind, node);
        let skip: Vec<Node> = [Some(name), node.child_by_field_name("type_parameters")]
            .into_iter()
            .flatten()
            .collect();
        self.types.push(self.text(name).to_owned());
        self.except(node, &skip);
        self.types.pop();
    }

    fn function(&mut self, node: Node) {
        let Some(name) = node.child_by_field_name("name") else {
            return self.children(node);
        };
        let kind = match node.kind() {
            "method_declaration" if self.has(node, "static") => Kind::StaticMethod,
            "method_declaration" => Kind::Method,
            _ => Kind::Constructor,
        };
        match kind {
            // As the spec says, and scip-typescript writes it.
            Kind::Constructor => {
                self.declare_as("<constructor>", self.range(name), kind, self.range(node))
            }
            _ => self.declare(name, kind, node),
        }
        let skip: Vec<Node> = [Some(name), node.child_by_field_name("type_parameters")]
            .into_iter()
            .flatten()
            .collect();
        let locals = self.locals_in(node);
        self.locals.push(locals);
        self.except(node, &skip);
        self.locals.pop();
    }

    fn field(&mut self, node: Node) {
        // A `static final` field of a primitive or `String` type is a constant,
        // as every field of an interface is (`constant_declaration`), with a
        // value that is one literal, which the model then knows to be a
        // scalar. Other fields are not declared in this stage.
        let scalar = node.child_by_field_name("type").is_some_and(|written| {
            matches!(
                self.text(written),
                "int"
                    | "long"
                    | "short"
                    | "byte"
                    | "double"
                    | "float"
                    | "boolean"
                    | "char"
                    | "String"
                    | "java.lang.String"
            )
        });
        let constant = scalar
            && (node.kind() == "constant_declaration"
                || (self.has(node, "static") && self.has(node, "final")));
        if constant {
            let declarators: Vec<Node> = all_children(node)
                .into_iter()
                .filter(|child| child.kind() == "variable_declarator")
                .collect();
            for declarator in declarators {
                if let Some(name) = self
                    .first_name(declarator)
                    .filter(|_| self.literal_value(declarator))
                {
                    self.declare(name, Kind::Constant, node);
                }
            }
        }
        self.children(node);
    }

    fn chain(&mut self, node: Node) {
        // `a.b.c()` is `(a.b).c()`: back to where it starts.
        let mut path = Vec::new();
        let mut arguments = Vec::new();
        let mut base = node;
        loop {
            if base.kind() == "method_invocation" {
                arguments.push((base.id(), base.child_by_field_name("arguments")));
            }
            let name = base.child_by_field_name(if base.kind() == "field_access" {
                "field"
            } else {
                "name"
            });
            if let Some(name) = name {
                path.push((self.text(name).to_owned(), self.range(name)));
            }
            match base.child_by_field_name("object") {
                Some(object) => base = object,
                None => break,
            }
        }
        path.reverse();
        let bare = base.id() == node.id();
        // Whether the base is read through `visit`, which reads the arguments of a call.
        let visited = match base.kind() {
            "identifier" | "type_identifier" => {
                path.insert(0, (self.text(base).to_owned(), self.range(base)));
                self.use_(path, false);
                false
            }
            // `this.items`: a member of the class, named on its own.
            "this" if path.len() == 1 => {
                self.use_(path, true);
                false
            }
            // `foo()`: a method called on its own name, which reads what it takes below.
            _ if bare => {
                self.use_(path, false);
                false
            }
            // `foo().bar`, `super.bar`, `this.a.b`: the base is visited, the members are left alone.
            _ => {
                self.visit(base);
                true
            }
        };
        // What the calls take as arguments is code too, whichever they hang on.
        // A base that was visited read the arguments of its own call.
        for (owner, argument) in arguments {
            if !(owner == base.id() && visited)
                && let Some(argument) = argument
            {
                self.visit(argument);
            }
        }
    }

    /// `Type::member` is one path, as `Type.member` is, and `this::member` a
    /// member of the class. A constructor's `Type::new` is read as it is written.
    fn reference(&mut self, node: Node) {
        // Named children only: the `::` is a token of its own.
        let parts: Vec<Node> = node.named_children(&mut node.walk()).collect();
        let is_name = |part: &Node| matches!(part.kind(), "identifier" | "type_identifier");
        let [qualifier, member] = parts[..] else {
            return self.children(node);
        };
        if !is_name(&member) {
            return self.children(node);
        }
        let written = (self.text(member).to_owned(), self.range(member));
        match qualifier.kind() {
            "this" => self.use_(vec![written], true),
            _ if is_name(&qualifier) => self.use_(
                vec![
                    (self.text(qualifier).to_owned(), self.range(qualifier)),
                    written,
                ],
                false,
            ),
            _ => self.children(node),
        }
    }

    fn scoped_type(&mut self, node: Node) {
        // `net.queue.Queue` in a type's place.
        let mut path = Vec::new();
        let mut base = node;
        loop {
            if base.kind() == "type_identifier" {
                path.push((self.text(base).to_owned(), self.range(base)));
                break;
            }
            let parts = all_children(base);
            let Some(name) = parts.last().copied() else {
                break;
            };
            path.push((self.text(name).to_owned(), self.range(name)));
            base = parts[0];
        }
        path.reverse();
        self.use_(path, false);
    }

    fn import(&mut self, node: Node) {
        let parts = all_children(node);
        let Some(target) = parts
            .iter()
            .find(|part| matches!(part.kind(), "identifier" | "scoped_identifier"))
        else {
            return;
        };
        let segments: Vec<String> = self.text(*target).split('.').map(str::to_owned).collect();
        // Java writes the star of `import a.b.*` as a node of its own, `asterisk`.
        let star = parts
            .iter()
            .any(|part| matches!(part.kind(), "*" | "asterisk"));
        let import = if star {
            Import::Star { target: segments }
        } else {
            let name = segments.last().cloned().unwrap_or_default();
            Import::Named {
                name,
                target: segments,
            }
        };
        self.facts.imports.push(import);
    }

    /// The variable of `for (T x : xs)` is no use.
    fn for_variable(&mut self, node: Node) {
        let skip = node.child_by_field_name("name");
        self.except(node, &skip.into_iter().collect::<Vec<_>>());
    }

    /// Whether the value of the declaration at `node` is one literal: `16`, `"a"`, `true`.
    fn literal_value(&self, node: Node) -> bool {
        let parts = all_children(node);
        parts
            .iter()
            .position(|part| part.kind() == "=")
            .and_then(|at| parts.get(at + 1))
            .is_some_and(|value| {
                value.kind().ends_with("_literal") || matches!(value.kind(), "true" | "false")
            })
    }

    /// The names that parameters, local variables, caught errors, `instanceof`
    /// bindings and resources take inside `node`.
    fn locals_in(&self, node: Node) -> HashSet<String> {
        let mut names = HashSet::new();
        let mut stack = vec![node];
        while let Some(current) = stack.pop() {
            match current.kind() {
                "variable_declarator"
                | "formal_parameter"
                | "catch_formal_parameter"
                | "instanceof_expression"
                | "resource" => {
                    if let Some(name) = current.child_by_field_name("name") {
                        names.insert(self.text(name).to_owned());
                    }
                }
                // The variable of a `for`, or the parameters of a lambda.
                "enhanced_for_statement" | "lambda_expression" => {
                    let name = current.child_by_field_name(
                        if current.kind() == "enhanced_for_statement" {
                            "name"
                        } else {
                            "parameters"
                        },
                    );
                    if let Some(name) = name {
                        self.identifiers(name, &mut names);
                    }
                }
                _ => {}
            }
            stack.extend(all_children(current));
        }
        names
    }

    fn identifiers(&self, node: Node, names: &mut HashSet<String>) {
        if node.kind() == "identifier" {
            names.insert(self.text(node).to_owned());
        }
        for child in all_children(node) {
            self.identifiers(child, names);
        }
    }
}
```


- [x] **Step 4: Run the tests**

Run: `cargo test --release -- tree:: 2>&1 | tail -30`
Expected: PASS, fourteen tests: the writer's, the line table's, the Kotlin walker's eight and the Java walker's four. On a failure, print the tree as in Task 1.4, with `tree-sitter-java`'s `node-types.json`.

The Java walker's tests were checked by mutation as the Kotlin walker's. Four arms of `visit` change nothing a test can see, because every block of statements now opens a scope whose locals hold the same names: the `for` variable, the bare parameters of a lambda, a caught error and a resource. They stay: each is right where no scope is opened.

- [x] **Step 5: Commit**

```bash
cargo fmt
git add src/languages/tree
git commit -m "Read what a Java file declares, imports and names"
```

### Task 1.6: The symbol table and the resolver

**Files:**
- Create: `src/languages/tree/table.rs`
- Modify: `src/languages/tree/mod.rs`

- [x] **Step 1: Write the failing tests**

Create `src/languages/tree/table.rs` with the tests only:

```rust
#[cfg(test)]
mod tests {
    use super::super::Declaration;
    use super::*;

    /// A file for the table: (module, package, [(path, kind, companion)]).
    type Input = (
        &'static str,
        &'static str,
        &'static [(&'static [&'static str], Kind, bool)],
    );

    fn table(files: &[Input]) -> Table {
        let files: Vec<(String, String, Facts)> = files
            .iter()
            .map(|&(module, package, declarations)| {
                let facts = Facts {
                    declarations: declarations
                        .iter()
                        .map(|(path, kind, companion)| Declaration {
                            path: path.iter().map(|name| name.to_string()).collect(),
                            kind: *kind,
                            name: [0, 0, 0, 0],
                            whole: [0, 0, 0, 0],
                            companion: *companion,
                        })
                        .collect(),
                    ..Facts::default()
                };
                (module.to_owned(), package.to_owned(), facts)
            })
            .collect();
        let declared: Vec<Declared<'_>> = files
            .iter()
            .map(|(module, package, facts)| Declared {
                module,
                language: "kotlin",
                package,
                facts,
            })
            .collect();
        Table::new(&declared)
    }

    fn use_(path: &[&str], enclosing: &[&str]) -> Use {
        Use {
            path: path
                .iter()
                .enumerate()
                .map(|(at, name)| (name.to_string(), [at as u32, 0, at as u32, 1]))
                .collect(),
            member: false,
            enclosing: enclosing.iter().map(|name| name.to_string()).collect(),
        }
    }

    fn named(table: &Table, resolved: &[(usize, Range)]) -> Vec<String> {
        resolved
            .iter()
            .map(|(id, _)| {
                format!(
                    "{}:{}",
                    table.items[*id].module,
                    table.items[*id].path.join("::")
                )
            })
            .collect()
    }

    fn parts(dotted: &str) -> Vec<String> {
        dotted.split('.').map(str::to_owned).collect()
    }

    #[test]
    fn a_name_of_the_same_package_resolves_and_two_modules_declaring_it_leave_it_alone() {
        let table = table(&[
            (
                "a",
                "net.queue",
                &[
                    (&["Stream"], Kind::Class, false),
                    (&["listen"], Kind::Function, false),
                ],
            ),
            ("b", "net.queue", &[(&["Stream"], Kind::Class, false)]),
        ]);
        let stream = use_(&["Stream"], &[]);
        let same = Scope {
            module: "a",
            package: "net.queue",
            imports: &[],
        };
        assert_eq!(named(&table, &table.resolve(&stream, &same)), ["a:Stream"]);
        let listen = use_(&["listen"], &[]);
        assert_eq!(named(&table, &table.resolve(&listen, &same)), ["a:listen"]);
        // A star import sees both modules: two symbols, so nothing.
        let imports = [Import::Star {
            target: parts("net.queue"),
        }];
        let other = Scope {
            module: "c",
            package: "net.app",
            imports: &imports,
        };
        assert!(table.resolve(&stream, &other).is_empty());
    }

    #[test]
    fn a_members_are_found_through_its_types_name_and_through_its_companion() {
        let table = table(&[(
            "net",
            "net.socket",
            &[
                (&["Socket"], Kind::Class, false),
                (&["Socket", "Companion"], Kind::Class, true),
                (&["Socket", "Companion", "MOST"], Kind::Constant, false),
                (&["Socket", "listen"], Kind::StaticMethod, false),
                (&["Socket", "Nested"], Kind::Class, false),
                (&["Socket", "Nested", "VALUE"], Kind::Constant, false),
            ],
        )]);
        let imports = [
            Import::Named {
                name: "Socket".to_owned(),
                target: parts("net.socket.Socket"),
            },
            Import::Named {
                name: "MOST".to_owned(),
                target: parts("net.socket.Socket.Companion.MOST"),
            },
        ];
        let app = Scope {
            module: "app",
            package: "net.app",
            imports: &imports,
        };
        // `Socket.MOST` and `Socket.listen()`: through the class, into its companion.
        assert_eq!(
            named(
                &table,
                &table.resolve(&use_(&["Socket", "MOST"], &[]), &app)
            ),
            ["net:Socket", "net:Socket::Companion::MOST"]
        );
        assert_eq!(
            named(
                &table,
                &table.resolve(&use_(&["Socket", "listen"], &[]), &app)
            ),
            ["net:Socket", "net:Socket::listen"]
        );
        // `Socket.Nested.VALUE`: a type inside a type.
        assert_eq!(
            named(
                &table,
                &table.resolve(&use_(&["Socket", "Nested", "VALUE"], &[]), &app)
            ),
            [
                "net:Socket",
                "net:Socket::Nested",
                "net:Socket::Nested::VALUE"
            ]
        );
        // The import of a member names it.
        assert_eq!(
            named(&table, &table.resolve(&use_(&["MOST"], &[]), &app)),
            ["net:Socket::Companion::MOST"]
        );
        // `this.MOST` and a bare `MOST` inside `Socket` are its companion's.
        let inside = Scope {
            module: "net",
            package: "net.socket",
            imports: &[],
        };
        let mut own = use_(&["MOST"], &["Socket"]);
        own.member = true;
        assert_eq!(
            named(&table, &table.resolve(&own, &inside)),
            ["net:Socket::Companion::MOST"]
        );
        assert_eq!(
            named(
                &table,
                &table.resolve(&use_(&["MOST"], &["Socket"]), &inside)
            ),
            ["net:Socket::Companion::MOST"]
        );
    }

    #[test]
    fn an_alias_gives_its_new_name_and_two_candidates_resolve_nothing() {
        let table = table(&[
            (
                "net",
                "net.log",
                &[
                    (&["Log"], Kind::Class, false),
                    (&["Logger"], Kind::Class, false),
                ],
            ),
            ("net", "net.util", &[(&["Log"], Kind::Class, false)]),
        ]);
        let imports = [
            Import::Named {
                name: "L".to_owned(),
                target: parts("net.log.Log"),
            },
            Import::Star {
                target: parts("net.util"),
            },
        ];
        let scope = Scope {
            module: "net",
            package: "net.app",
            imports: &imports,
        };
        assert_eq!(
            named(&table, &table.resolve(&use_(&["L"], &[]), &scope)),
            ["net:Log"]
        );
        // An explicit import does not silence a star import's name: two candidates.
        let both = [
            Import::Named {
                name: "Log".to_owned(),
                target: parts("net.log.Log"),
            },
            imports[1].clone(),
        ];
        let scope = Scope {
            module: "net",
            package: "net.app",
            imports: &both,
        };
        assert!(table.resolve(&use_(&["Log"], &[]), &scope).is_empty());
        // The star import alone gives the one `Log` of the package it names.
        let star = [imports[1].clone()];
        let scope = Scope {
            module: "net",
            package: "net.app",
            imports: &star,
        };
        assert_eq!(
            named(&table, &table.resolve(&use_(&["Log"], &[]), &scope)),
            ["net:Log"]
        );
    }

    #[test]
    fn a_fully_qualified_name_resolves_when_its_first_name_is_a_packages() {
        let table = table(&[("net", "net.queue", &[(&["Stream"], Kind::Class, false)])]);
        let scope = Scope {
            module: "app",
            package: "net.app",
            imports: &[],
        };
        assert_eq!(
            named(
                &table,
                &table.resolve(&use_(&["net", "queue", "Stream"], &[]), &scope)
            ),
            ["net:Stream"]
        );
        // `Stream.run`: `Stream` is no package, so the whole is no fully qualified name.
        assert!(
            table
                .resolve(&use_(&["Stream", "run"], &[]), &scope)
                .is_empty()
        );
    }

    #[test]
    fn overloads_share_one_symbol() {
        let table = table(&[(
            "net",
            "net.queue",
            &[
                (&["push"], Kind::Function, false),
                (&["push"], Kind::Function, false),
            ],
        )]);
        let scope = Scope {
            module: "net",
            package: "net.queue",
            imports: &[],
        };
        assert_eq!(
            named(&table, &table.resolve(&use_(&["push"], &[]), &scope)),
            ["net:push"]
        );
        assert_eq!(table.items.len(), 2);
        assert_eq!(table.symbol(0), table.symbol(1));
        assert_eq!(
            table.symbol(0),
            "deslop-jvm kotlin net 0 `net.queue`/`push`()."
        );
    }

    #[test]
    fn a_member_written_after_this_is_looked_for_among_its_types_members_only() {
        let table = table(&[
            (
                "net",
                "net.socket",
                &[
                    (&["Socket"], Kind::Class, false),
                    (&["close"], Kind::Function, false),
                ],
            ),
            ("net", "net.log", &[(&["Log"], Kind::Class, false)]),
        ]);
        let imports = [Import::Named {
            name: "Log".to_owned(),
            target: parts("net.log.Log"),
        }];
        let inside = Scope {
            module: "net",
            package: "net.socket",
            imports: &imports,
        };
        // A bare `close` inside `Socket` is the function of its package: `Socket` declares no such member.
        assert_eq!(
            named(
                &table,
                &table.resolve(&use_(&["close"], &["Socket"]), &inside)
            ),
            ["net:close"]
        );
        // `this.close` is a member of `Socket` or nothing, and `this.Log` is never an import's name.
        let mut own = use_(&["close"], &["Socket"]);
        own.member = true;
        assert!(
            table.resolve(&own, &inside).is_empty(),
            "{:?}",
            named(&table, &table.resolve(&own, &inside))
        );
        let mut wrong = use_(&["Log"], &["Socket"]);
        wrong.member = true;
        assert!(
            table.resolve(&wrong, &inside).is_empty(),
            "{:?}",
            named(&table, &table.resolve(&wrong, &inside))
        );
    }

    #[test]
    fn a_star_import_of_a_type_gives_its_members_and_a_path_ends_where_nothing_fits() {
        let table = table(&[(
            "net",
            "net.socket",
            &[
                (&["Socket"], Kind::Class, false),
                (&["Socket", "Companion"], Kind::Class, true),
                (&["Socket", "Companion", "MOST"], Kind::Constant, false),
                (&["Socket", "listen"], Kind::StaticMethod, false),
            ],
        )]);
        // The type is imported by its name, and its members by the star: the star alone does not name the type.
        let imports = [
            Import::Named {
                name: "Socket".to_owned(),
                target: parts("net.socket.Socket"),
            },
            Import::Star {
                target: parts("net.socket.Socket"),
            },
        ];
        let app = Scope {
            module: "app",
            package: "net.app",
            imports: &imports,
        };
        assert_eq!(
            named(&table, &table.resolve(&use_(&["MOST"], &[]), &app)),
            ["net:Socket::Companion::MOST"]
        );
        assert_eq!(
            named(&table, &table.resolve(&use_(&["listen"], &[]), &app)),
            ["net:Socket::listen"]
        );
        // `Socket.missing`: `Socket` is read, and the path ends where nothing fits.
        assert_eq!(
            named(
                &table,
                &table.resolve(&use_(&["Socket", "missing"], &[]), &app)
            ),
            ["net:Socket"]
        );
    }

    #[test]
    fn each_name_of_a_resolved_path_keeps_where_it_is_written_and_symbols_are_as_the_decoder_reads_them()
     {
        let table = table(&[(
            "net",
            "net.socket",
            &[
                (&["Socket"], Kind::Class, false),
                (&["Socket", "Companion"], Kind::Class, true),
                (&["Socket", "Companion", "MOST"], Kind::Constant, false),
                (&["Socket", "listen"], Kind::StaticMethod, false),
                (&["State"], Kind::Enum, false),
                (&["State", "IDLE"], Kind::EnumMember, false),
            ],
        )]);
        let imports = [Import::Named {
            name: "Socket".to_owned(),
            target: parts("net.socket.Socket"),
        }];
        let app = Scope {
            module: "app",
            package: "net.app",
            imports: &imports,
        };
        let written = |resolved: &[(usize, Range)]| {
            resolved
                .iter()
                .map(|(id, range)| (table.items[*id].path.join("::"), *range))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            written(&table.resolve(&use_(&["Socket", "MOST"], &[]), &app)),
            [
                ("Socket".to_owned(), [0, 0, 0, 1]),
                ("Socket::Companion::MOST".to_owned(), [1, 0, 1, 1])
            ]
        );
        // A name written from its package is one reference, to what the whole of it names.
        assert_eq!(
            written(&table.resolve(&use_(&["net", "socket", "State", "IDLE"], &[]), &app)),
            [("State::IDLE".to_owned(), [3, 0, 3, 1])]
        );
        let symbols: Vec<String> = (0..table.items.len()).map(|id| table.symbol(id)).collect();
        assert_eq!(
            symbols,
            [
                "deslop-jvm kotlin net 0 `net.socket`/Socket#",
                "deslop-jvm kotlin net 0 `net.socket`/Socket#Companion#",
                "deslop-jvm kotlin net 0 `net.socket`/Socket#Companion#MOST.",
                "deslop-jvm kotlin net 0 `net.socket`/Socket#`listen`().",
                "deslop-jvm kotlin net 0 `net.socket`/State#",
                "deslop-jvm kotlin net 0 `net.socket`/State#IDLE.",
            ]
        );
        // What the index writes for a declaration is the symbol of the item it declares.
        assert_eq!(
            table.declared(
                "kotlin",
                "net",
                "net.socket",
                &parts("Socket.Companion.MOST"),
                Kind::Constant
            ),
            symbols[2]
        );
        assert_eq!(
            table.declared(
                "kotlin",
                "net",
                "net.socket",
                &parts("State.IDLE"),
                Kind::EnumMember
            ),
            symbols[5]
        );
        let read = crate::scip::Symbol::parse(&symbols[3]).unwrap().unwrap();
        assert_eq!(read.item_name(), "Socket::listen");
    }

    #[test]
    fn the_same_names_in_a_kotlin_file_and_in_a_java_file_are_two_symbols() {
        let facts = |paths: &[&[&str]]| Facts {
            declarations: paths
                .iter()
                .map(|path| Declaration {
                    path: path.iter().map(|name| name.to_string()).collect(),
                    kind: Kind::Class,
                    name: [0, 0, 0, 0],
                    whole: [0, 0, 0, 0],
                    companion: false,
                })
                .collect(),
            ..Facts::default()
        };
        let (kotlin, java) = (facts(&[&["Stream"]]), facts(&[&["Stream"]]));
        let files = [
            Declared {
                module: "net",
                language: "kotlin",
                package: "net.queue",
                facts: &kotlin,
            },
            Declared {
                module: "net",
                language: "java",
                package: "net.queue",
                facts: &java,
            },
        ];
        let table = Table::new(&files);
        let scope = Scope {
            module: "net",
            package: "net.queue",
            imports: &[],
        };
        // Two languages of one package: the same name fits two symbols, so nothing.
        assert!(table.resolve(&use_(&["Stream"], &[]), &scope).is_empty());
        assert_ne!(table.symbol(0), table.symbol(1));
    }
}
```


- [x] **Step 2: Run them to see them fail**

Run: `cargo test --release -- tree::table 2>&1 | tail -15`
Expected: `0 passed; 0 failed` for that filter: the file is not part of the crate yet.

- [x] **Step 3: Write the table and the resolver**

Add `mod table;` under `mod kotlin;` in `src/languages/tree/mod.rs`. Above the tests in `src/languages/tree/table.rs`:

```rust
//! The symbol table of the whole build, and how a name the code writes is
//! resolved to one symbol of it, or to nothing. A name resolves when exactly
//! one symbol fits; reporting less is accepted, and a wrong reference is a defect.

use std::collections::{HashMap, HashSet};

use super::{Facts, Import, Kind, Range, Use};

/// One declared item.
pub struct Item {
    /// The Gradle module that declares it: the package field of its symbol.
    pub module: String,
    /// The language its file is written in, as the index names it.
    pub language: &'static str,
    /// The package it is declared in.
    pub package: String,
    /// Its names from the package: `["RunQueue", "push"]`.
    pub path: Vec<String>,
    pub kind: Kind,
}

/// A file for the table.
pub struct Declared<'a> {
    pub module: &'a str,
    pub language: &'static str,
    pub package: &'a str,
    pub facts: &'a Facts,
}

/// Where a use is written.
pub struct Scope<'a> {
    pub module: &'a str,
    pub package: &'a str,
    pub imports: &'a [Import],
}

#[derive(Default)]
pub struct Table {
    items: Vec<Item>,
    /// By fully qualified name. Several when more than one module declares it.
    by_fqn: HashMap<String, Vec<usize>>,
    /// What the packages declare directly, by name.
    top: HashMap<String, Vec<usize>>,
    /// What each type declares, by the type's fully qualified name and the member's name.
    members: HashMap<(String, String), Vec<usize>>,
    /// Each type's companion object, by the type's fully qualified name.
    companions: HashMap<String, String>,
    /// The first name of every package: what a fully qualified use starts with.
    roots: HashSet<String>,
}

impl Table {
    pub fn new(files: &[Declared<'_>]) -> Table {
        let mut table = Table::default();
        for file in files {
            table.roots.insert(
                file.package
                    .split('.')
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
            );
            for declaration in &file.facts.declarations {
                let Some((name, owners)) = declaration.path.split_last() else {
                    continue;
                };
                let owner = qualified(file.package, owners);
                let id = table.items.len();
                table.items.push(Item {
                    module: file.module.to_owned(),
                    language: file.language,
                    package: file.package.to_owned(),
                    path: declaration.path.clone(),
                    kind: declaration.kind,
                });
                if owners.is_empty() {
                    table.top.entry(name.clone()).or_default().push(id);
                } else {
                    table
                        .members
                        .entry((owner.clone(), name.clone()))
                        .or_default()
                        .push(id);
                }
                if declaration.companion {
                    table.companions.insert(owner, table.items[id].fqn());
                }
                table
                    .by_fqn
                    .entry(table.items[id].fqn())
                    .or_default()
                    .push(id);
            }
        }
        table
    }

    /// The symbol the index writes for the item `id`.
    pub fn symbol(&self, id: usize) -> String {
        symbol(&self.items[id])
    }

    /// The symbol of an item that `module` declares in `package`.
    pub fn declared(
        &self,
        language: &'static str,
        module: &str,
        package: &str,
        path: &[String],
        kind: Kind,
    ) -> String {
        symbol(&Item {
            module: module.to_owned(),
            language,
            package: package.to_owned(),
            path: path.to_owned(),
            kind,
        })
    }

    /// The candidates that name different symbols: overloads share one.
    fn distinct(&self, candidates: &[usize]) -> Vec<usize> {
        let mut found: Vec<usize> = Vec::new();
        for &id in candidates {
            let same = found.iter().any(|&seen| {
                self.items[seen].package == self.items[id].package
                    && self.items[seen].module == self.items[id].module
                    && self.items[seen].language == self.items[id].language
                    && self.items[seen].path == self.items[id].path
            });
            if !same {
                found.push(id);
            }
        }
        found
    }

    /// The items that the names of `use_` stand for, each with where it is
    /// written, or nothing.
    pub fn resolve(&self, use_: &Use, scope: &Scope<'_>) -> Vec<(usize, Range)> {
        let Some((first, rest)) = use_.path.split_first() else {
            return Vec::new();
        };
        let name = first.0.as_str();
        // Written from its package: `net.queue.RunQueue`.
        if use_.path.len() > 1 && self.roots.contains(name) {
            let written: Vec<&str> = use_.path.iter().map(|(name, _)| name.as_str()).collect();
            if let [only, ..] = self.find(&written.join("."))[..] {
                return vec![(only, use_.path[use_.path.len() - 1].1)];
            }
        }
        let mut candidates: Vec<usize> = Vec::new();
        // The class's own members, and those of every type it is written in.
        for at in 0..use_.enclosing.len() {
            let owner = qualified(scope.package, &use_.enclosing[..=at]);
            candidates.extend(self.members_of(&owner, name));
        }
        // `this.x` is a member of the class it is written in, never an import's
        // or a package's name: for it the members above are all there is.
        if !use_.member {
            // The explicit imports.
            for import in scope.imports {
                if let Import::Named {
                    name: imported,
                    target,
                } = import
                    && imported == name
                {
                    candidates.extend(self.find(&target.join(".")));
                }
            }
            // The names of the same package, in the same module.
            if let Some(same) = self.top.get(name) {
                candidates.extend(
                    same.iter()
                        .filter(|&&id| {
                            self.items[id].package == scope.package
                                && self.items[id].module == scope.module
                        })
                        .copied(),
                );
            }
            // The star imports: a package's names, or a type's members.
            for import in scope.imports {
                let Import::Star { target } = import else {
                    continue;
                };
                let written = target.join(".");
                if let Some(types) = self.by_fqn.get(&written) {
                    for &type_ in types {
                        candidates.extend(self.members_of(&self.items[type_].fqn(), name));
                    }
                } else if let Some(found) = self.top.get(name) {
                    candidates.extend(
                        found
                            .iter()
                            .filter(|&&id| self.items[id].package == written)
                            .copied(),
                    );
                }
            }
        }
        let candidates = self.distinct(&candidates);
        let [mut current, ..] = candidates[..] else {
            return Vec::new();
        };
        if candidates.len() > 1 {
            return Vec::new();
        }
        let mut found = vec![(current, first.1)];
        // The names written after it: members of the type it names.
        for (name, range) in rest {
            let next = self.distinct(&self.members_of(&self.items[current].fqn(), name));
            let [only, ..] = next[..] else {
                break;
            };
            if next.len() > 1 {
                break;
            }
            found.push((only, *range));
            current = only;
        }
        found
    }

    /// What `owner` declares under `name`, and what its companion does.
    fn members_of(&self, owner: &str, name: &str) -> Vec<usize> {
        let key = (owner.to_owned(), name.to_owned());
        let mut found = self.members.get(&key).cloned().unwrap_or_default();
        if let Some(companion) = self.companions.get(owner) {
            found.extend(
                self.members
                    .get(&(companion.clone(), name.to_owned()))
                    .into_iter()
                    .flatten()
                    .copied(),
            );
        }
        found
    }

    /// The items a fully qualified name stands for.
    fn find(&self, fqn: &str) -> &[usize] {
        self.by_fqn.get(fqn).map_or(&[], Vec::as_slice)
    }
}

impl Item {
    /// `net.queue.RunQueue.push`: the package's name and the path's, joined.
    fn fqn(&self) -> String {
        qualified(&self.package, &self.path)
    }
}

/// The package's name and the path's names, joined with dots. An empty
/// package, a file with no `package` line, is no part.
fn qualified(package: &str, path: &[String]) -> String {
    std::iter::once(package)
        .filter(|package| !package.is_empty())
        .chain(path.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(".")
}

/// The symbol the index writes for an item, in the descriptors the decoder
/// reads: the package in backticks, a type ending in `#`, a function in
/// `` `name`() ``, and a field or a constant ending in `.`.
pub fn symbol(item: &Item) -> String {
    let mut text = format!(
        "deslop-jvm {} {} 0 `{}`/",
        item.language, item.module, item.package
    );
    let last = item.path.len().saturating_sub(1);
    for (at, name) in item.path.iter().enumerate() {
        if at < last || item.kind.is_type() {
            text.push_str(&descriptor(name));
            text.push('#');
        } else if matches!(
            item.kind,
            Kind::Method | Kind::StaticMethod | Kind::Constructor | Kind::Function
        ) {
            text.push_str(&format!("`{}`().", name.replace('`', "``")));
        } else {
            text.push_str(&descriptor(name));
            text.push('.');
        }
    }
    text
}

/// A descriptor's name: as written when it is a plain name, in backticks otherwise.
fn descriptor(name: &str) -> String {
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '+' | '-'));
    if plain {
        name.to_owned()
    } else {
        format!("`{}`", name.replace('`', "``"))
    }
}
```


- [x] **Step 4: Run the tests**

Run: `cargo test --release -- tree::table 2>&1 | tail -30`
Expected: PASS, nine tests.

The table's tests were checked by mutation as the walkers'. One rule was added to the resolver in the execution, since the spec says a name written after `this.` is a member of the class: such a use is looked for among the members of the types it is written in, and never among the imports or the names of the package. Without it `this.close()` resolved to a function `close` of the package.

- [x] **Step 5: Commit**

```bash
cargo fmt
git add src/languages/tree
git commit -m "Resolve the names Kotlin and Java code write against the build's symbols"
```

### Task 1.7: The index: parse, resolve, write

**Files:**
- Modify: `src/languages/tree/mod.rs`

- [x] **Step 1: Write the failing test**

In `mod tests` in `src/languages/tree/mod.rs`:

```rust
    #[test]
    fn an_index_names_each_use_with_the_symbol_of_what_it_declares() {
        let sources = [
            Source {
                module: "netlib",
                path: "netlib/src/main/kotlin/netlib/net/kinds/Stream.kt",
                text: "package netlib.net.kinds\n\nimport netlib.net.socket.BACKLOG_MOST\n\nclass Stream {\n    companion object {\n        fun open(backlog: Int): Stream? = if (backlog > BACKLOG_MOST) null else Stream(backlog)\n    }\n}\n",
            },
            Source {
                module: "netlib",
                path: "netlib/src/main/kotlin/netlib/net/socket/Socket.kt",
                text: "package netlib.net.socket\n\nimport netlib.net.kinds.Stream\n\nconst val BACKLOG_MOST = 16\n\nfun listen(backlog: Int): Stream? = Stream.open(backlog)\n",
            },
        ];
        let indexed = index(&sources);
        assert_eq!(indexed.files, 2);
        assert!(indexed.unparsed.is_empty(), "{:?}", indexed.unparsed);
        let read = crate::scip::read(&indexed.bytes).unwrap();
        assert_eq!(read.documents.len(), 2);
        let socket = &read.documents[1];
        assert_eq!(socket.language, Some("kotlin"));
        // The package comes first, and it is a definition.
        assert_eq!(
            socket.occurrences[0].symbol,
            "deslop-jvm kotlin netlib 0 `netlib.net.socket`/"
        );
        assert!(socket.occurrences[0].definition);
        let references: Vec<&str> = socket
            .occurrences
            .iter()
            .filter(|occurrence| !occurrence.definition)
            .map(|occurrence| occurrence.symbol)
            .collect();
        assert_eq!(
            references,
            [
                "deslop-jvm kotlin netlib 0 `netlib.net.kinds`/Stream#",
                "deslop-jvm kotlin netlib 0 `netlib.net.kinds`/Stream#",
                "deslop-jvm kotlin netlib 0 `netlib.net.kinds`/Stream#Companion#`open`().",
            ]
        );
        let kinds: Vec<(&str, u64)> = socket
            .symbols
            .iter()
            .map(|information| (information.symbol, information.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                (
                    "deslop-jvm kotlin netlib 0 `netlib.net.socket`/BACKLOG_MOST.",
                    8
                ),
                (
                    "deslop-jvm kotlin netlib 0 `netlib.net.socket`/`listen`().",
                    17
                ),
            ]
        );
        // After the package: every definition and every use where it is written, a use that
        // comes before what it names included. `(is a definition, where its name starts, what it names)`.
        let written: Vec<(bool, (u32, u32), &str)> = socket
            .occurrences
            .iter()
            .map(|occurrence| {
                let range = occurrence.range;
                let names = occurrence.symbol.rsplit('/').next().unwrap_or_default();
                (
                    occurrence.definition,
                    (range.start.line, range.start.column),
                    names,
                )
            })
            .collect();
        assert_eq!(
            written,
            [
                (true, (0, 8), ""),
                (true, (4, 10), "BACKLOG_MOST."),
                (true, (6, 4), "`listen`()."),
                (false, (6, 26), "Stream#"),
                (false, (6, 36), "Stream#"),
                (false, (6, 43), "Stream#Companion#`open`()."),
            ]
        );
        // A definition says what encloses it: `listen` is the whole of its line.
        let listen = &socket.occurrences[2];
        assert_eq!(
            listen.enclosing.map(|whole| (
                whole.start.line,
                whole.start.column,
                whole.end.line,
                whole.end.column
            )),
            Some((6, 0, 6, 56))
        );
    }

    #[test]
    fn a_java_file_an_unparsed_file_and_a_file_with_no_package_are_indexed_as_they_are() {
        let sources = [
            Source {
                module: "netlib",
                path: "netlib/src/main/java/netlib/net/App.java",
                text: "package netlib.net;\n\nimport netlib.net.util.Tool;\n\nclass App {\n    Tool make() { return new Tool(); }\n    static final int MOST = 16;\n}\n",
            },
            Source {
                module: "netlib",
                path: "netlib/src/main/java/netlib/net/util/Tool.java",
                text: "package netlib.net.util;\n\nclass Tool {\n    int size = ;\n}\n",
            },
            Source {
                module: "netlib",
                path: "netlib/src/main/kotlin/Loose.kt",
                text: "class Loose\n",
            },
            // A use written above the `package` line: a file's annotation.
            Source {
                module: "netlib",
                path: "netlib/src/main/kotlin/netlib/net/Annotated.kt",
                text: "@file:JvmName(\"Sockets\")\n\npackage netlib.net\n\nclass Annotated\n\nannotation class JvmName\n",
            },
        ];
        let indexed = index(&sources);
        assert_eq!(indexed.files, 4);
        // What did not parse is named, with how many nodes of it did not.
        assert_eq!(indexed.unparsed.len(), 1, "{:?}", indexed.unparsed);
        assert_eq!(
            indexed.unparsed[0].0,
            "netlib/src/main/java/netlib/net/util/Tool.java"
        );
        assert!(indexed.unparsed[0].1 >= 1, "{}", indexed.unparsed[0].1);
        let read = crate::scip::read(&indexed.bytes).unwrap();
        // The language is read from each file's name, and the documents keep the order of their files.
        let languages: Vec<&str> = read
            .documents
            .iter()
            .filter_map(|document| document.language)
            .collect();
        assert_eq!(languages, ["java", "java", "kotlin", "kotlin"]);
        let app = &read.documents[0];
        // Where each occurrence is written, in the file's order: a use of `Tool` comes before the
        // constant it is written under.
        let written: Vec<(bool, (u32, u32), &str)> = app
            .occurrences
            .iter()
            .map(|occurrence| {
                let range = occurrence.range;
                let names = occurrence.symbol.rsplit('/').next().unwrap_or_default();
                (
                    occurrence.definition,
                    (range.start.line, range.start.column),
                    names,
                )
            })
            .collect();
        assert_eq!(
            written,
            [
                (true, (0, 8), ""),
                (true, (4, 6), "App#"),
                (false, (5, 4), "Tool#"),
                (true, (5, 9), "App#`make`()."),
                (false, (5, 29), "Tool#"),
                (true, (6, 21), "App#MOST."),
            ]
        );
        assert_eq!(
            app.occurrences[4].symbol,
            "deslop-jvm java netlib 0 `netlib.net.util`/Tool#"
        );
        // The definition of `App`: its name, and the whole class as what encloses it.
        let class = &app.occurrences[1];
        assert!(class.definition);
        let (range, whole) = (class.range, class.enclosing.unwrap());
        assert_eq!(
            (
                range.start.line,
                range.start.column,
                range.end.line,
                range.end.column
            ),
            (4, 6, 4, 9)
        );
        assert_eq!(
            (
                whole.start.line,
                whole.start.column,
                whole.end.line,
                whole.end.column
            ),
            (4, 0, 7, 1)
        );
        // A file with no `package` line: its package is named by nothing, at the file's start.
        let loose = &read.documents[2];
        assert_eq!(
            loose.occurrences[0].symbol,
            "deslop-jvm kotlin netlib 0 ``/"
        );
        let range = loose.occurrences[0].range;
        assert_eq!(
            (
                range.start.line,
                range.start.column,
                range.end.line,
                range.end.column
            ),
            (0, 0, 0, 0)
        );
        // The package's definition comes first even where a use is written above the `package` line.
        let annotated = &read.documents[3];
        let written: Vec<(bool, (u32, u32), &str)> = annotated
            .occurrences
            .iter()
            .map(|occurrence| {
                let range = occurrence.range;
                let names = occurrence.symbol.rsplit('/').next().unwrap_or_default();
                (
                    occurrence.definition,
                    (range.start.line, range.start.column),
                    names,
                )
            })
            .collect();
        assert_eq!(
            written,
            [
                (true, (2, 8), ""),
                (false, (0, 6), "JvmName#"),
                (true, (4, 6), "Annotated#"),
                (true, (6, 17), "JvmName#"),
            ]
        );
    }
}
```


- [x] **Step 2: Run it to see it fail**

Run: `cargo test --release -- tree::tests 2>&1 | tail -15`
Expected: FAIL, `error[E0412]: cannot find type `Source` in this scope`.

- [x] **Step 3: Write the entry point**

Under `mod scip;` in `src/languages/tree/mod.rs`:

```rust
use std::collections::HashMap;

use table::Table;

/// A file to index: the package field of its symbols (`module`), its path in
/// the index, and its text.
pub struct Source<'a> {
    pub module: &'a str,
    pub path: &'a str,
    pub text: &'a str,
}

/// An index, and what its parse found.
pub struct Indexed {
    pub bytes: Vec<u8>,
    pub files: usize,
    /// Each file that did not parse cleanly, with its count of error nodes.
    pub unparsed: Vec<(String, usize)>,
}

/// The SCIP index of `sources`. Every symbol's package field is its file's `module`.
pub fn index(sources: &[Source<'_>]) -> Indexed {
    let reads = read_all(sources);
    let declared: Vec<table::Declared<'_>> = sources
        .iter()
        .zip(&reads)
        .map(|(source, (facts, _))| table::Declared {
            module: source.module,
            language: language(source.path),
            package: package(facts),
            facts,
        })
        .collect();
    let table = Table::new(&declared);
    let documents: Vec<scip::Document> = sources
        .iter()
        .zip(&reads)
        .map(|(source, (facts, _))| document(source, facts, &table))
        .collect();
    Indexed {
        unparsed: sources
            .iter()
            .zip(&reads)
            .filter(|(_, (facts, _))| facts.errors > 0)
            .map(|(source, (facts, _))| (source.path.to_owned(), facts.errors))
            .collect(),
        files: sources.len(),
        bytes: scip::index(&documents),
    }
}

/// One document: the package's definition first, then every definition and
/// every resolved use, in the order they are written.
fn document(source: &Source<'_>, facts: &Facts, table: &Table) -> scip::Document {
    let language = language(source.path);
    let package = package(facts);
    let symbols: Vec<(String, u64)> = facts
        .declarations
        .iter()
        .map(|declaration| {
            (
                table.declared(
                    language,
                    source.module,
                    package,
                    &declaration.path,
                    declaration.kind,
                ),
                declaration.kind.number(),
            )
        })
        .collect();
    // The model reads a document's module from its first definition.
    let mut occurrences = vec![scip::Occurrence {
        range: facts
            .package
            .as_ref()
            .map_or([0, 0, 0, 0], |(_, range)| *range),
        symbol: format!("deslop-jvm {language} {} 0 `{package}`/", source.module),
        definition: true,
        enclosing: None,
    }];
    occurrences.extend(facts.declarations.iter().zip(&symbols).map(
        |(declaration, (symbol, _))| scip::Occurrence {
            range: declaration.name,
            symbol: symbol.clone(),
            definition: true,
            enclosing: Some(declaration.whole),
        },
    ));
    let scope = table::Scope {
        module: source.module,
        package,
        imports: &facts.imports,
    };
    for use_ in &facts.uses {
        for (id, range) in table.resolve(use_, &scope) {
            occurrences.push(scip::Occurrence {
                range,
                symbol: table.symbol(id),
                definition: false,
                enclosing: None,
            });
        }
    }
    let mut rest = occurrences.split_off(1);
    rest.sort_unstable_by_key(|occurrence| (occurrence.range[0], occurrence.range[1]));
    occurrences.extend(rest);
    scip::Document {
        path: source.path.to_owned(),
        language,
        occurrences,
        symbols,
    }
}

/// `kotlin` or `java`, as the index names a document's language.
fn language(path: &str) -> &'static str {
    if path.ends_with(".kt") {
        "kotlin"
    } else {
        "java"
    }
}

fn package(facts: &Facts) -> &str {
    facts.package.as_ref().map_or("", |(name, _)| name.as_str())
}

/// Every file's facts, parsed in parallel: a parser per language per thread.
fn read_all<'a>(sources: &[Source<'a>]) -> Vec<(Facts, Lines<'a>)> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let batch = sources.len().div_ceil(threads).max(1);
    let mut reads: Vec<Option<(Facts, Lines<'a>)>> = sources.iter().map(|_| None).collect();
    std::thread::scope(|scope| {
        for (sources, reads) in sources.chunks(batch).zip(reads.chunks_mut(batch)) {
            scope.spawn(move || {
                let mut parsers: HashMap<&'static str, tree_sitter::Parser> = HashMap::new();
                for (source, slot) in sources.iter().zip(reads.iter_mut()) {
                    *slot = Some(read(source, &mut parsers));
                }
            });
        }
    });
    reads
        .into_iter()
        .map(|read| read.expect("every file was read"))
        .collect()
}

fn read<'a>(
    source: &Source<'a>,
    parsers: &mut HashMap<&'static str, tree_sitter::Parser>,
) -> (Facts, Lines<'a>) {
    let language = language(source.path);
    let parser = parsers.entry(language).or_insert_with(|| {
        let grammar: tree_sitter::Language = if language == "kotlin" {
            tree_sitter_kotlin_ng::LANGUAGE.into()
        } else {
            tree_sitter_java::LANGUAGE.into()
        };
        let mut parser = tree_sitter::Parser::new();
        // A grammar that ships with the binary always loads.
        parser.set_language(&grammar).expect("a bundled grammar");
        parser
    });
    let lines = Lines::new(source.text);
    let facts = match parser.parse(source.text, None) {
        Some(tree) if language == "kotlin" => kotlin::read(source.text, &tree, &lines),
        Some(tree) => java::read(source.text, &tree, &lines),
        // Only a timeout or a cancellation gives no tree: nothing of it is read.
        None => Facts {
            errors: 1,
            ..Facts::default()
        },
    };
    (facts, lines)
}

```


- [x] **Step 4: Run the tests**

Run: `cargo test --release -- tree:: 2>&1 | tail -30`
Expected: PASS, twenty-five tests.

The index's tests were checked by mutation as the others. Two things they hold that the first draft did not: after the package's definition, every occurrence stands where it is written, a use that is written above what it names included; and the package's definition is the first occurrence even where a use is written above the `package` line, as a file's annotation is, because the model reads a document's module from its first definition.

- [x] **Step 5: Read what clippy says of the new code, then commit**

Run: `cargo clippy --release --all-targets --locked 2>&1 | grep -A12 -E '^error|^warning' | grep -B2 -A10 'languages/tree' | head -80`
Expected: no suggestion for `src/languages/tree`, only warnings that its items are never used. They end when Task 1.9 calls the front end. Take every other suggestion: clippy reads the code as a compiler would, which a transcript does not. `-D warnings` comes in Task 1.11, when everything is used.

```bash
cargo fmt
cargo test --release --no-fail-fast 2>&1 | tail -5
git add src/languages/tree
git commit -m "Index Kotlin and Java files into SCIP"
```

### Task 1.8: The two languages, Gradle modules, and `--source-set`

**Files:**
- Modify: `src/languages/mod.rs`
- Modify: `src/languages/detect.rs`
- Modify: `src/main.rs`

- [x] **Step 1: Write the failing tests**

In `src/languages/mod.rs`: the two languages join the list of the first test,

```rust
        for language in [
            Language::Rust,
            Language::Python,
            Language::TypeScript,
            Language::JavaScript,
            Language::Kotlin,
            Language::Java,
        ] {
```

and a test is added for how a module is named:

```rust
    #[test]
    fn a_gradle_module_is_named_by_its_path_and_by_its_directory_at_the_start() {
        let root = std::env::temp_dir().join(format!("{TOOL}-jvm-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for module in ["outer/inner", "outer/ui", "inner/ui", "with space"] {
            let source = root.join(module).join("src/main/kotlin/x/X.kt");
            std::fs::create_dir_all(source.parent().unwrap()).unwrap();
            std::fs::write(source, "package x\n").unwrap();
            std::fs::write(
                root.join(module).join("build.gradle.kts"),
                "plugins { java }\n",
            )
            .unwrap();
        }
        let names = |start: &Path| {
            detect(start, None, &[])
                .unwrap()
                .into_iter()
                .map(|project| project.name())
                .collect::<Vec<_>>()
        };
        // Two modules called `ui` stay apart; whitespace becomes `-`.
        assert_eq!(
            names(&root),
            ["inner/ui", "outer/inner", "outer/ui", "with-space"]
        );
        // At the start itself, the module is its directory's name.
        assert_eq!(names(&root.join("outer/inner")), ["inner"]);
        std::fs::remove_dir_all(&root).unwrap();
    }
```


In `src/languages/detect.rs`: the helper and the three tests take the source sets. `found` calls `detect(root, language, &[])`, and so does every `detect(&root, ..)` in the file. Then two tests are added:

```rust
    #[test]
    fn a_gradle_module_is_a_project_with_its_kotlin_and_java_files_in_the_source_sets_selected() {
        let root = tree(
            "gradle",
            &[
                ("app/build.gradle.kts", "plugins { java }\n"),
                ("app/src/main/java/com/x/A.kt", "package com.x\n"),
                ("app/src/main/kotlin/com/x/B.java", "package com.x\n"),
                ("app/src/main/res/values/strings.xml", ""),
                // A Kotlin file outside `java` or `kotlin` is no source.
                ("app/src/main/other/E.kt", "package com.x\n"),
                ("app/src/flavorOne/java/com/x/C.kt", "package com.x\n"),
                ("app/src/test/java/com/x/ATest.kt", "package com.x\n"),
                ("app/src/androidTest/java/com/x/D.kt", "package com.x\n"),
                ("app/build/generated/source/C.kt", "package com.x\n"),
                ("lib/build.gradle", "plugins { java }\n"),
                ("lib/src/main/java/com/y/Y.kt", "package com.y\n"),
                ("only/build.gradle", "plugins { java }\n"),
                ("only/src/main/java/com/z/Z.java", "package com.z;\n"),
            ],
        );
        let projects = |sets: &[String]| {
            detect(&root, None, sets)
                .unwrap()
                .into_iter()
                .map(|p| (p.prefix.clone(), p.language, p.files.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            projects(&[]),
            [
                (
                    "app/".to_owned(),
                    Language::Kotlin,
                    // In the walk's order: `androidTest`, `main`, `test`.
                    vec![
                        "src/androidTest/java/com/x/D.kt".to_owned(),
                        "src/main/java/com/x/A.kt".to_owned(),
                        "src/main/kotlin/com/x/B.java".to_owned(),
                        "src/test/java/com/x/ATest.kt".to_owned(),
                    ]
                ),
                (
                    "lib/".to_owned(),
                    Language::Kotlin,
                    vec!["src/main/java/com/y/Y.kt".to_owned()]
                ),
                // A module is Java until a Kotlin file is found in it.
                (
                    "only/".to_owned(),
                    Language::Java,
                    vec!["src/main/java/com/z/Z.java".to_owned()]
                ),
            ]
        );
        let flavor = vec!["flavorOne".to_owned()];
        assert!(
            projects(&flavor)[0]
                .2
                .contains(&"src/flavorOne/java/com/x/C.kt".to_owned())
        );
        // Either name keeps a module that has Kotlin and Java both.
        assert_eq!(detect(&root, Some(Language::Java), &[]).unwrap().len(), 3);
        assert_eq!(detect(&root, Some(Language::Kotlin), &[]).unwrap().len(), 3);
        // A source set that no module has is an error.
        let error = detect(&root, None, &["nope".to_owned()])
            .err()
            .expect("a source set that no module has is an error")
            .to_string();
        assert!(error.contains("--source-set nope"), "{error}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn kotlin_or_java_asked_for_by_name_needs_no_gradle_module() {
        let root = tree(
            "loose-jvm",
            &[
                ("tools/A.kt", "package tools\n"),
                ("tools/B.java", "package tools;\n"),
                ("tools/ya.make", "OWNER(g)\n"),
            ],
        );
        assert!(detect(&root, None, &[]).is_err());
        assert_eq!(
            found(&root, Some(Language::Java)),
            [(
                "".to_owned(),
                Language::Kotlin,
                vec!["tools/A.kt".to_owned(), "tools/B.java".to_owned()]
            )]
        );
        assert_eq!(found(&root, Some(Language::Kotlin)).len(), 1);
        std::fs::remove_dir_all(&root).unwrap();
        // A tree of Java files only is a Java project when Java is asked for by name.
        let java = tree("loose-java", &[("tools/B.java", "package tools;\n")]);
        // Asked for as Kotlin, it is still a Java project: the family's name is whichever file is found.
        assert_eq!(
            found(&java, Some(Language::Kotlin)),
            [(
                "".to_owned(),
                Language::Java,
                vec!["tools/B.java".to_owned()]
            )]
        );
        assert_eq!(
            found(&java, Some(Language::Java)),
            [(
                "".to_owned(),
                Language::Java,
                vec!["tools/B.java".to_owned()]
            )]
        );
        std::fs::remove_dir_all(&java).unwrap();
    }
```


In `src/main.rs`, at the end of `mod tests`:

```rust
    #[test]
    fn a_source_set_may_be_named_more_than_once_and_needs_a_name() {
        let source_sets = parsed(&["--source-set", "flavorOne", "--source-set=testFlavorOne"])
            .unwrap()
            .source_sets;
        assert_eq!(source_sets, ["flavorOne", "testFlavorOne"]);
        assert!(parsed(&["--source-set", "--json"]).is_err());
        // A name given as nothing is no name.
        assert!(parsed(&["--source-set="]).is_err());
    }
```


- [x] **Step 2: Run them to see them fail**

Run: `cargo test --release -- languages main 2>&1 | tail -30`
Expected: FAIL, `error[E0599]: no variant named `Kotlin` found for enum `Language``, and `detect` taking two arguments where three are given.

- [x] **Step 3: Add the two languages**

In `src/model/mod.rs`, export the source-set rule, which `detect` uses below:

```rust
pub use from_scip::{is_test_source_set, Syntax, build as build_from_scip};
```

In `src/languages/mod.rs`:

```rust
pub enum Language {
    Rust,
    Python,
    TypeScript,
    JavaScript,
    Kotlin,
    Java,
}

impl Language {
    /// `None` for `auto`, which takes every language found.
    pub fn parse(name: &str) -> Result<Option<Language>, String> {
        match name {
            "auto" => Ok(None),
            "rust" => Ok(Some(Language::Rust)),
            "python" => Ok(Some(Language::Python)),
            "typescript" => Ok(Some(Language::TypeScript)),
            "javascript" => Ok(Some(Language::JavaScript)),
            "kotlin" => Ok(Some(Language::Kotlin)),
            "java" => Ok(Some(Language::Java)),
            other => Err(format!(
                "unknown language '{other}': expected rust, python, typescript, javascript, kotlin, java or auto"
            )),
        }
    }

    /// Kotlin and Java, one family: a Gradle module holds both.
    pub fn is_jvm(self) -> bool {
        matches!(self, Language::Kotlin | Language::Java)
    }
}
```

In `impl fmt::Display for Language`: `Language::Kotlin => "kotlin",` and `Language::Java => "java",`.

`name` names a Gradle module by its path, and falls back to the directory where nothing is before it:

```rust
    /// The name its package goes by in reports: `name` in `pyproject.toml`
    /// or `package.json`, else its directory's; a Gradle module's path from
    /// where the run started, so two modules called `ui` stay apart.
    fn name(&self) -> String {
        let declared = match self.language {
            Language::Python => pyproject_name(&self.root.join("pyproject.toml")),
            Language::TypeScript | Language::JavaScript => {
                package_json_name(&self.root.join("package.json"))
            }
            Language::Kotlin | Language::Java => Some(self.prefix.trim_end_matches('/').to_owned()),
            Language::Rust => None,
        };
        let name = declared.filter(|name| !name.is_empty());
        let name = name.unwrap_or_else(|| directory_name(&self.root));
        // A SCIP symbol ends a field at a space.
        name.replace(char::is_whitespace, "-")
    }
```


- [x] **Step 4: Find Gradle modules and their source sets**

In `src/languages/detect.rs`:

```rust
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
```


```rust
/// What says a directory is a Gradle module.
const GRADLE_MANIFESTS: [&str; 2] = ["build.gradle", "build.gradle.kts"];
```

`detect`:

```rust
/// The projects below `start`, of `language` or of every language. A Gradle
/// module's files are those of `main`, of the tests' source sets, and of the
/// source sets named in `source_sets`.
pub fn detect(start: &Path, language: Option<Language>, source_sets: &[String]) -> Result<Vec<Project>, Error> {
    let mut found = Found {
        selected: source_sets.to_vec(),
        ..Found::default()
    };
    let rust_around = cargo_around(start);
    if rust_around {
        found.projects.push(Project {
            language: Language::Rust,
            root: start.to_owned(),
            prefix: String::new(),
            files: Vec::new(),
        });
    }
    let owners = Owners {
        rust: rust_around,
        python: None,
        script: None,
        jvm: None,
    };
    found.walk(start, start, owners, true)?;
    let mut projects: Vec<Project> = found
        .projects
        .into_iter()
        .filter(|project| project.language == Language::Rust || has_sources(project))
        .collect();
    // A source set named on the command line is one some Gradle module has.
    for source_set in source_sets {
        if !found.source_sets.contains(source_set) {
            return Err(Error::new(format!(
                "--source-set {source_set}: no Gradle module below {} has a src/{source_set} directory",
                start.display()
            )));
        }
    }
    if let Some(language) = language {
        // Kotlin and Java are one family: either name keeps the Gradle modules.
        projects.retain(|project| {
            project.language == language || (language.is_jvm() && project.language.is_jvm())
        });
        if projects.is_empty() && language != Language::Rust {
            // Asked for by name: the start is the project, manifest or not.
            projects.extend(loose_project(start, language)?);
        }
    }
    projects.sort_by(|a, b| (&a.prefix, a.language).cmp(&(&b.prefix, b.language)));
    if projects.is_empty() {
        return Err(nothing_found(start, language));
    }
    Ok(projects)
}
```

The `None` arm of `nothing_found` names the Gradle files too:

```rust
        None => "not inside a Cargo workspace, and no pyproject.toml, setup.py, setup.cfg, \
                 requirements.txt, Pipfile, package.json, tsconfig.json or build.gradle(.kts) \
                 with sources below it"
            .to_owned(),
```

`Found` and `Owners`:

```rust
#[derive(Default)]
struct Found {
    /// By the index each was found at; a project's files are added as the
    /// walk passes them.
    projects: Vec<Project>,
    /// The source sets named with `--source-set`.
    selected: Vec<String>,
    /// Every source set directory a Gradle module below has.
    source_sets: BTreeSet<String>,
    /// A project with no manifest, which takes every file below it.
    loose: bool,
}

/// The project of each family that the files of a directory belong to, by
/// its place in `Found::projects`.
#[derive(Clone, Copy)]
struct Owners {
    /// A Cargo workspace holds this directory: cargo finds its own members.
    rust: bool,
    python: Option<usize>,
    script: Option<usize>,
    jvm: Option<usize>,
}
```

In `walk`, after the `package.json` line:

```rust
        // A Gradle module: a project until a module nested in it starts.
        if GRADLE_MANIFESTS.iter().any(|name| has(name)) {
            owners.jvm = Some(self.add(start, directory, Language::Java));
        }
```

and after `entries.sort_by_key(std::fs::DirEntry::file_name);`:

```rust
        // Which source sets its Gradle modules have, for `--source-set`.
        if owners.jvm.is_some() && directory.file_name().is_some_and(|name| name == "src") {
            self.source_sets.extend(
                entries
                    .iter()
                    .filter(|entry| entry.path().is_dir())
                    .map(|entry| entry.file_name().to_string_lossy().into_owned()),
            );
        }
```

`add_file`, whole:

```rust
    fn add_file(&mut self, path: &Path, name: &str, owners: Owners) {
        let Some(family) = family(name) else {
            return;
        };
        let owner = match family {
            Family::Python => owners.python,
            Family::TypeScript | Family::JavaScript => owners.script,
            Family::Kotlin | Family::Java => owners.jvm,
        };
        let Some(project) = owner.map(|at| &mut self.projects[at]) else {
            return;
        };
        if generated(path, name) {
            return;
        }
        let Ok(relative) = path.strip_prefix(&project.root) else {
            return;
        };
        let parts: Vec<_> = relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect();
        // A Gradle module's sources are in its source sets; a project with
        // no manifest takes every file.
        if matches!(family, Family::Kotlin | Family::Java)
            && !self.loose
            && !in_source_set(&parts, &self.selected)
        {
            return;
        }
        project.files.push(parts.join("/"));
        match family {
            Family::TypeScript => project.language = Language::TypeScript,
            Family::Kotlin => project.language = Language::Kotlin,
            _ => {}
        }
    }
```

`loose_project`, whole:

```rust
/// A project of `language` at `start` itself, with every source file below it.
fn loose_project(start: &Path, language: Language) -> Result<Option<Project>, Error> {
    let mut found = Found {
        loose: true,
        ..Found::default()
    };
    // JavaScript until a TypeScript file is found, and Java until a Kotlin
    // one, as the walk finds them.
    let family = match language {
        Language::TypeScript => Language::JavaScript,
        Language::Kotlin => Language::Java,
        other => other,
    };
    let at = found.add(start, start, family);
    let owners = match language {
        Language::Python => Owners {
            rust: true,
            python: Some(at),
            script: None,
            jvm: None,
        },
        Language::Kotlin | Language::Java => Owners {
            rust: true,
            python: None,
            script: None,
            jvm: Some(at),
        },
        _ => Owners {
            rust: true,
            python: None,
            script: Some(at),
            jvm: None,
        },
    };
    found.walk(start, start, owners, false)?;
    let project = found.projects.swap_remove(at);
    let wanted = if language.is_jvm() {
        project.language.is_jvm()
    } else {
        project.language == language
    };
    Ok((wanted && has_sources(&project)).then_some(project))
}

/// Whether a Gradle module's file is in a source set the run reads: `main`,
/// one named with `--source-set`, or one of tests'. Under `src/<set>/java` or
/// `src/<set>/kotlin`.
fn in_source_set(parts: &[Cow<'_, str>], selected: &[String]) -> bool {
    parts.len() >= 4
        && &*parts[0] == "src"
        && matches!(&*parts[2], "java" | "kotlin")
        && (&*parts[1] == "main"
            || crate::model::is_test_source_set(&parts[1])
            || selected.iter().any(|set| set == &*parts[1]))
}
```

`Family` and `family` take their two more members. `is_declaration`, which follows them in the file, stays as it is:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Python,
    TypeScript,
    JavaScript,
    Kotlin,
    Java,
}

/// The family a file's name says it is source of, if any.
fn family(name: &str) -> Option<Family> {
    let (_, extension) = name.rsplit_once('.')?;
    match extension {
        "py" => Some(Family::Python),
        "kt" => Some(Family::Kotlin),
        "java" => Some(Family::Java),
        "ts" | "tsx" | "mts" | "cts" if !is_declaration(name) => Some(Family::TypeScript),
        "js" | "jsx" | "mjs" | "cjs" => Some(Family::JavaScript),
        _ => None,
    }
}
```

- [x] **Step 5: Add `--source-set`**

In `src/main.rs`:

`Options` gets a field after `language`:

```rust
    /// The Gradle source sets to read besides `main`.
    source_sets: Vec<String>,
```

initialized with `source_sets: Vec::new(),`. `FLAGS` has one more:

```rust
const FLAGS: [(&str, bool); 10] = [
    ("--language", true),
    ("--source-set", true),
    ("--allow", true),
    ("--update-allow", true),
    ("--target", true),
    ("--features", true),
    ("--all-features", false),
    ("--no-default-features", false),
    ("--json", false),
    ("--sarif", false),
];
```

The line that says which flags may repeat:

```rust
        if given.contains(&flag) && !matches!(flag, "--target" | "--features" | "--source-set") {
```

The arm, after `"--language"`:

```rust
            "--source-set" => {
                if value.is_empty() {
                    return Err("'--source-set' needs a name".to_owned());
                }
                options.source_sets.push(value.to_owned());
            }
```

In `run`:

```rust
    let projects = languages::detect(&start, options.language, &options.source_sets)?;
```

The comment above `parse_arguments` and the usage text tell it:

```rust
/// Reads the command line as cargo reads its own: a flag's value is the next
/// word, or follows `=` in the flag's own (`--target=<triple>`, `-F=a,b`) or
/// `-F` (`-Fa,b`); only `--target`, `--features` and `--source-set` may be
/// given more than once.
```

In `usage`, the first lines and the option:

```
usage: {TOOL} [crate_or_mod] [--language <language>] [--source-set <name>]
       [--allow <path>] [--update-allow <path>] [--target <triple>]
       [-F, --features <features>] [--all-features] [--no-default-features]
       [--json | --sarif]

Runs architectural lints (module-cycle, tangle, field-leak, shallow-module,
wide-directory, long-file) on the projects found here: the Cargo workspace
around this directory, and the Rust, Python, TypeScript, JavaScript, Kotlin
and Java projects below it, each package or Gradle module on its own.

options:
  <crate_or_mod>               check only one crate, package or module
                               (e.g. my-crate, my_crate::store, api::app.models)
  --language <language>        rust, python, typescript, javascript, kotlin,
                               java, or auto (the default): which projects to
                               check. Kotlin and Java are one family: either
                               keeps the Gradle modules and, where there is
                               none, takes the current directory
  --source-set <name>          also read src/<name> of the Gradle modules,
                               besides src/main; may be given more than once
```

and the paragraph on indexers ends:

```
Rust is indexed by rust-analyzer, Python by scip-python, TypeScript and
JavaScript by scip-typescript; each must be installed for its projects.
Kotlin and Java are read by this tool itself, with no build.
```

- [x] **Step 6: Run the tests and commit**

Run: `cargo test --release --no-fail-fast 2>&1 | tail -30`
Expected: PASS, except `tests/end_to_end.rs` for want of `rust-analyzer`. Do not run clippy with `-D warnings` yet: the front end's items are unused until Task 1.9.

The task's tests were checked by mutation. The one rule no unit test holds is `run` handing the named source sets to `detect`: the source-set test of Task 1.10 holds it.

```bash
cargo fmt
git add src
git commit -m "Find Gradle modules and their source sets for Kotlin and Java"
```

### Task 1.9: The build's index, and the model of a module

**Files:**
- Create: `src/languages/jvm.rs`
- Modify: `src/languages/mod.rs`
- Modify: `src/languages/index.rs`
- Modify: `src/main.rs`
- Modify: `tests/languages.rs`

- [x] **Step 1: Write the failing tests**

In `src/languages/mod.rs`, at the end of `mod tests`:

```rust
    #[test]
    fn a_module_with_kotlin_and_java_is_described_with_both() {
        let root = std::env::temp_dir().join(format!("{TOOL}-jvm-describe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for file in [
            "build.gradle",
            "src/main/java/A.java",
            "src/main/kotlin/B.kt",
        ] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let projects = detect(&root, None, &[]).unwrap();
        assert_eq!(projects[0].describe(), ". (kotlin, java)");
        std::fs::remove_dir_all(&root).unwrap();
    }
```


In `tests/languages.rs`, at the end of the file. These do not sit behind `indexers()`: nothing outside the binary is needed.

```rust
/// A Gradle module's Kotlin and Java files are one project, whose Java class
/// a Kotlin file resolves, and the reverse.
#[test]
fn a_gradle_modules_kotlin_and_java_files_are_one_project() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("languages")
        .join("mixed");
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "queue/build.gradle.kts", "plugins { java }\n");
    write(
        &root,
        "queue/src/main/kotlin/queue/kinds/Stream.kt",
        "package queue.kinds\n\nimport queue.socket.SocketLimits.BACKLOG_MOST\n\nclass Stream {\n    companion object {\n        fun open(backlog: Int): Stream? = if (backlog > BACKLOG_MOST) null else Stream(backlog)\n    }\n}\n",
    );
    write(
        &root,
        "queue/src/main/java/queue/socket/SocketLimits.java",
        "package queue.socket;\n\npublic interface SocketLimits {\n    int BACKLOG_MOST = 16;\n}\n",
    );
    write(
        &root,
        "queue/src/main/java/queue/socket/Sockets.java",
        "package queue.socket;\n\nimport queue.kinds.Stream;\n\npublic final class Sockets {\n    private Sockets() {}\n\n    public static Stream listen(int backlog) {\n        return Stream.open(backlog);\n    }\n}\n",
    );
    let run = run(&root, &[]);
    assert_eq!(run.code, Some(1), "{}", run.stderr);
    assert!(
        run.stdout
            .contains("error[module-cycle]: 2 modules in `queue` use each other in a circle"),
        "{}",
        run.stdout
    );
    assert_eq!(
        keys(&root, &[]),
        ["module-cycle queue::kinds,queue::socket"]
    );
    // Either name keeps the module.
    assert_eq!(
        keys(&root, &["--language", "java"]),
        ["module-cycle queue::kinds,queue::socket"]
    );
}
```


- [x] **Step 2: Run them to see them fail**

Run: `cargo test --release -- a_gradle_module 2>&1 | tail -30`
Expected: FAIL: `describe` says `. (kotlin)` for the module, without `java`, and the run on the mixed module fails: until Step 4 a JVM project's `model` goes the way a TypeScript project's does and looks for `scip-typescript`, which ends the run with an error.

- [x] **Step 3: Build the index once a run**

Create `src/languages/jvm.rs`:

```rust
//! The index of every Kotlin and Java file of a run, built once and shared by
//! the Gradle modules it holds: the front end's symbol table must see the
//! whole build. Kept in the cache like the other indexers' indexes, and read
//! again when a source file or the front end changes.

use std::collections::hash_map::DefaultHasher;
use std::hash::Hasher;
use std::path::{Path, PathBuf};

use super::index::cache_root;
use super::{Project, tree};
use crate::{Error, TOOL};

/// A file to index: its module's name, its path in the index, and its text.
type File = (String, String, String);
/// A file that did not parse cleanly, and its count of error nodes.
type Unparsed = (String, usize);

/// The index of a run's JVM files.
pub struct JvmBuild {
    bytes: Vec<u8>,
    files: usize,
    /// Each file that did not parse cleanly, with its count of error nodes.
    unparsed: Vec<Unparsed>,
}

impl JvmBuild {
    /// The index of the JVM projects among `projects`, or `None` when there
    /// are none.
    pub fn new(
        start: &Path,
        source_sets: &[String],
        projects: &[Project],
    ) -> Result<Option<JvmBuild>, Error> {
        let mut files: Vec<File> = Vec::new();
        let mut modules = 0;
        for project in projects.iter().filter(|project| project.language.is_jvm()) {
            modules += 1;
            let module = project.name();
            for file in &project.files {
                let on_disk = project.root.join(file);
                let text = std::fs::read_to_string(&on_disk)
                    .map_err(|e| Error::new(format!("{}: {e}", on_disk.display())))?;
                files.push((module.clone(), format!("{}{file}", project.prefix), text));
            }
        }
        if files.is_empty() {
            return Ok(None);
        }
        let directory = cache_dir(start, source_sets);
        if let Some((bytes, unparsed)) = cached(&directory, &files) {
            return Ok(Some(JvmBuild {
                bytes,
                files: files.len(),
                unparsed,
            }));
        }
        eprintln!(
            "{TOOL}: indexing {} Kotlin and Java files of {} module{}",
            files.len(),
            modules,
            if modules == 1 { "" } else { "s" }
        );
        let sources: Vec<tree::Source<'_>> = files
            .iter()
            .map(|(module, path, text)| tree::Source {
                module: module.as_str(),
                path,
                text,
            })
            .collect();
        let indexed = tree::index(&sources);
        let _ = std::fs::create_dir_all(&directory);
        write(&directory.join("index.scip"), &indexed.bytes)?;
        write(
            &directory.join("index.stamp"),
            stored(&files, &indexed.unparsed).as_bytes(),
        )?;
        Ok(Some(JvmBuild {
            bytes: indexed.bytes,
            files: indexed.files,
            unparsed: indexed.unparsed,
        }))
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The lines that end a run where some file did not parse cleanly: how
    /// many, and which.
    pub fn warn(&self) {
        if self.unparsed.is_empty() {
            return;
        }
        eprintln!(
            "{TOOL}: {} of {} Kotlin and Java files did not parse cleanly; names inside their error nodes are missed",
            self.unparsed.len(),
            self.files
        );
        for (path, errors) in &self.unparsed {
            eprintln!(
                "  {path}: {errors} error node{}",
                if *errors == 1 { "" } else { "s" }
            );
        }
    }
}

/// Where the index of a run is kept: each start directory and selection of
/// source sets apart.
fn cache_dir(start: &Path, source_sets: &[String]) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    hasher.write(start.to_string_lossy().as_bytes());
    hasher.write(source_sets.join(",").as_bytes());
    cache_root()
        .join(TOOL)
        .join(format!("{:016x}", hasher.finish()))
}

/// What the index is built from: the front end's version, the build of the
/// program that runs, and every file's path and hash.
fn stamp(files: &[File]) -> String {
    let mut lines: Vec<String> = files
        .iter()
        .map(|(_, path, text)| {
            let mut hasher = DefaultHasher::new();
            hasher.write(text.as_bytes());
            format!("{:016x} {path}", hasher.finish())
        })
        .collect();
    lines.sort();
    format!(
        "{}\n{}\n{}\n",
        tree::FRONT_END_VERSION,
        build(),
        lines.join("\n")
    )
}

/// The running program's build, by when it was last written and how long it
/// is: a rebuilt front end never reads an old index, whichever version it
/// says. Nothing, where the program cannot be known.
fn build() -> String {
    let Some(program) = std::env::current_exe().ok() else {
        return String::new();
    };
    let Ok(written) = std::fs::metadata(&program) else {
        return String::new();
    };
    format!("{:?} {}", written.modified().ok(), written.len())
}

/// What is written to the stamp file: the stamp, then the files that did not
/// parse.
fn stored(files: &[File], unparsed: &[Unparsed]) -> String {
    let mut stored = stamp(files);
    stored.push_str(&format!("errors {}\n", unparsed.len()));
    for (path, errors) in unparsed {
        stored.push_str(&format!("{errors} {path}\n"));
    }
    stored
}

/// The cached index of exactly these files, with the files that did not parse.
fn cached(directory: &Path, files: &[File]) -> Option<(Vec<u8>, Vec<Unparsed>)> {
    let stored = std::fs::read_to_string(directory.join("index.stamp")).ok()?;
    let stamp = stamp(files);
    if !stored.starts_with(&stamp) {
        return None;
    }
    let mut unparsed = Vec::new();
    for line in stored[stamp.len()..].lines().skip(1) {
        let (errors, path) = line.split_once(' ')?;
        unparsed.push((path.to_owned(), errors.parse().ok()?));
    }
    Some((std::fs::read(directory.join("index.scip")).ok()?, unparsed))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    std::fs::write(path, bytes).map_err(|e| Error::new(format!("{}: {e}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty directory of this test's own.
    fn scratch(name: &str) -> PathBuf {
        let at = std::env::temp_dir().join(format!("{TOOL}-jvm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).unwrap();
        at
    }

    #[test]
    fn a_cached_index_is_read_again_only_while_every_file_and_the_front_end_are_the_same() {
        let cache = scratch("cache");
        let files: Vec<File> = vec![
            (
                "app".to_owned(),
                "app/src/A.kt".to_owned(),
                "class A\n".to_owned(),
            ),
            // A path with a space in it.
            (
                "app".to_owned(),
                "app/src/My File.java".to_owned(),
                "class B {}\n".to_owned(),
            ),
        ];
        let unparsed: Vec<Unparsed> = vec![("app/src/My File.java".to_owned(), 2)];
        write(&cache.join("index.scip"), b"index").unwrap();
        write(
            &cache.join("index.stamp"),
            stored(&files, &unparsed).as_bytes(),
        )
        .unwrap();
        // The same files in another order: the stamp does not depend on it. What did not parse is read back.
        let mut reordered = files.clone();
        reordered.swap(0, 1);
        assert_eq!(
            cached(&cache, &reordered),
            Some((b"index".to_vec(), unparsed.clone()))
        );
        // A file changed, one more, or two files' texts swapped: nothing is read again.
        let mut changed = files.clone();
        changed[0].2 = "class A2\n".to_owned();
        assert_eq!(cached(&cache, &changed), None);
        let mut other = files.clone();
        other.push((
            "app".to_owned(),
            "app/src/C.kt".to_owned(),
            "class C\n".to_owned(),
        ));
        assert_eq!(cached(&cache, &other), None);
        let mut swapped = files.clone();
        let (first, rest) = swapped.split_at_mut(1);
        std::mem::swap(&mut first[0].2, &mut rest[0].2);
        assert_eq!(cached(&cache, &swapped), None);
        // A line of the stamp that is not `count path`, or that has no space, makes the whole of it no stamp.
        write(
            &cache.join("index.stamp"),
            format!("{}errors 1\nx app/src/B.java\n", stamp(&files)).as_bytes(),
        )
        .unwrap();
        assert_eq!(cached(&cache, &files), None);
        write(
            &cache.join("index.stamp"),
            format!("{}errors 1\n2\n", stamp(&files)).as_bytes(),
        )
        .unwrap();
        assert_eq!(cached(&cache, &files), None);
        // A directory with no stamp in it: nothing is read again.
        let empty = scratch("empty");
        assert_eq!(cached(&empty, &files), None);
        std::fs::remove_dir_all(&cache).unwrap();
        std::fs::remove_dir_all(&empty).unwrap();
    }
}
```




In `src/languages/index.rs`, the cache is shared: `fn cache_root()` becomes `pub(super) fn cache_root()`.

In `src/languages/mod.rs`: `mod jvm;` with the other modules, `pub use jvm::JvmBuild;` under `pub use detect::detect;`, and the module's doc comment names the two languages:

```rust
//! The languages this tool reads, and the projects of each found where it
//! runs: a Cargo workspace through rust-analyzer, Python projects through
//! scip-python, TypeScript and JavaScript projects through scip-typescript,
//! Kotlin and Java Gradle modules through the front end of `tree`.
```

- [x] **Step 4: Give a JVM project its model**

In `src/languages/mod.rs`, `describe` names both languages of a module:

```rust
    /// `backend (python)`, `shop/api + demo (kotlin, java)`, or `. (rust)` where the run started.
    pub fn describe(&self) -> String {
        let place = self.prefix.trim_end_matches('/');
        let place = if place.is_empty() { "." } else { place };
        format!("{place} ({})", self.languages())
    }

    /// `python`, or `kotlin, java` for a Gradle module that holds both.
    fn languages(&self) -> String {
        match self.language {
            Language::Kotlin if self.files.iter().any(|file| file.ends_with(".java")) => {
                "kotlin, java".to_owned()
            }
            language => language.to_string(),
        }
    }
```

`model` takes the build's index, and a JVM project reads its model from it:

```rust
    /// Its model, read from a fresh or cached index. `configuration` is
    /// cargo's, which only a Rust project takes; `jvm` is the run's index of
    /// every JVM file, which the Kotlin and Java projects share.
    pub fn model(&self, configuration: &Configuration, jvm: Option<&JvmBuild>) -> Result<Model, Error> {
        if self.language.is_jvm() {
            // The run builds one index before it checks the first module.
            let build = jvm.expect("the JVM projects' index is built before one is checked");
            let index = scip::read(build.bytes())
                .map_err(|e| Error::new(format!("{}'s index: {e}", self.language)))?;
            let syntax = match self.language {
                Language::Java => Syntax::Java,
                _ => Syntax::Kotlin,
            };
            // The index's paths start where the run started; the files are read from the module.
            let files: Vec<String> = self
                .files
                .iter()
                .map(|file| format!("{}{file}", self.prefix))
                .collect();
            let read = |path: &str| {
                let on_disk = self.root.join(path.strip_prefix(&self.prefix).unwrap_or(path));
                std::fs::read_to_string(&on_disk)
                    .map_err(|e| Error::new(format!("{}: {e}", on_disk.display())))
            };
            let model = model::build_from_scip(&index, syntax, &self.name(), "", &files, read)?;
            if model.files.is_empty() && !self.files.is_empty() {
                return Err(Error::new(format!(
                    "{}: the front end indexed none of its {} Kotlin and Java files",
                    self.describe(),
                    self.files.len()
                )));
            }
            return Ok(model);
        }
```

and the rest of the function is as it was.

In `src/main.rs`, `run` builds the index once and prints the warning last:

```rust
    let projects = languages::detect(&start, options.language, &options.source_sets)?;
    let jvm = JvmBuild::new(&start, &options.source_sets, &projects)?;
    for project in &projects {
        if projects.len() > 1 {
            eprintln!("{TOOL}: checking {}", project.describe());
        }
        let model = project.model(&options.configuration, jvm.as_ref())?;
```

```rust
use languages::{JvmBuild, Language};
```

and before `return Ok(true);` in the `--update-allow` branch, and again after the `match options.format { .. }` that prints the report:

```rust
    if let Some(jvm) = &jvm {
        jvm.warn();
    }
```

- [x] **Step 5: Run the tests and commit**

Run: `cargo test --release -- a_gradle_module a_module_with 2>&1 | tail -40`
Expected: PASS. On the mixed module: `error[module-cycle]: 2 modules in `queue` use each other in a circle`.

The cache's stamp and its reading have a unit test, checked by mutation: the same files in another order are read again, a changed file, one more file, two files' texts swapped, a line that is not `count path` and a line with no space are not. The stamp holds the running program's build too, by when it was last written and how long it is. That was added in the execution: the version is raised by hand, and the first time it mattered a rebuilt program read the index of the build before it, in the integration tests and in a hand run alike. With the build in the stamp a rebuilt program indexes again, and one that was not rebuilt reads its cache. The binary was run by hand on a small tree of two modules: cold it prints that it indexes, warm it reads the cache, one changed file indexes again, `--source-set` adds a source set and one that no module has is an error, and a start inside a module names it by its directory.

```bash
cargo fmt
cargo test --release --no-fail-fast 2>&1 | tail -5
git add src tests
git commit -m "Build one index for a run's Kotlin and Java files and model each Gradle module from it"
```

### Task 1.10: The fixtures

Each fixture holds its Gradle module in a subdirectory named after the Rust crate (`netlib/`, `clean/`), with its packages starting with the crate's name. A test copies a fixture's contents to a temporary directory and runs there, so the module's name comes from that subdirectory, and its keys are the Rust fixture's.

**Files:**
- Create: `tests/fixtures/kt_module_cycle/**`, `tests/variants/kt_module_cycle/**`
- Create: `tests/fixtures/java_module_cycle/**`, `tests/variants/java_module_cycle/**`
- Create: `tests/fixtures/kt_clean/**`, `tests/fixtures/java_clean/**`
- Modify: `tests/languages.rs`

- [x] **Step 1: Write the failing tests**

At the end of `tests/languages.rs`:

```rust
/// Each restructuring of the Rust `module_cycle` and `clean` fixtures, written
/// in Kotlin and in Java: the same keys, by the languages' names.
#[test]
fn kotlin_and_java_report_what_rust_reports_for_the_same_code() {
    for family in ["kt_module_cycle", "java_module_cycle"] {
        let net = run(&project(family, None, family), &[]);
        assert!(
            net.stdout.contains(
                "error[module-cycle]: 2 modules in `netlib::net` use each other in a circle"
            ),
            "{family}: {}",
            net.stdout
        );
        let cycle = |members: &[&str]| {
            let members: Vec<String> = members
                .iter()
                .map(|member| format!("netlib::net::{member}"))
                .collect();
            vec![format!("module-cycle {}", members.join(","))]
        };
        assert_eq!(
            variant_keys(family, None),
            cycle(&["kinds", "socket"]),
            "{family}"
        );
        // Through a relay, three; moved away, or only tests making it, none.
        assert_eq!(
            variant_keys(family, Some("relayed")),
            cycle(&["kinds", "limits", "socket"]),
            "{family}"
        );
        for variant in ["moved", "for_tests"] {
            assert_eq!(
                variant_keys(family, Some(variant)),
                NONE,
                "{family} {variant}"
            );
        }
    }
    for family in ["kt_clean", "java_clean"] {
        let clean = run(&project(family, None, family), &[]);
        assert_eq!(clean.code, Some(0), "{}", clean.stderr);
        assert!(
            clean.stdout.contains("deslop-please: ok"),
            "{}",
            clean.stdout
        );
        assert_eq!(variant_keys(family, None), NONE, "{family}");
    }
}

#[test]
fn a_long_kotlin_or_java_file_and_a_wide_directory_are_reported() {
    for (family, file, directory, extension) in [
        (
            "kt_clean",
            "clean/src/main/kotlin/clean/socket/Socket.kt",
            "clean/src/main/kotlin/clean/many",
            "kt",
        ),
        (
            "java_clean",
            "clean/src/main/java/clean/socket/Socket.java",
            "clean/src/main/java/clean/many",
            "java",
        ),
    ] {
        let root = project(family, None, &format!("{family}-layout"));
        let original = std::fs::read_to_string(root.join(file)).unwrap();
        // 2,000 lines, and 15 files: at the most, not past it.
        let padded = format!(
            "{original}{}",
            "\n".repeat(2_000 - original.lines().count())
        );
        std::fs::write(root.join(file), &padded).unwrap();
        for n in 1..=15 {
            write(&root, &format!("{directory}/part{n}.{extension}"), "");
        }
        assert_eq!(keys(&root, &[]), NONE, "{family}");

        write(&root, &format!("{directory}/part16.{extension}"), "");
        std::fs::write(root.join(file), format!("{padded}\n")).unwrap();
        assert_eq!(
            keys(&root, &[]),
            [
                format!("long-file {file}"),
                format!("wide-directory {directory}/")
            ],
            "{family}"
        );
    }
}

#[test]
fn a_source_set_is_read_when_named_and_a_tree_without_gradle_needs_the_language_named() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("languages")
        .join("flavors");
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "app/build.gradle.kts", "plugins { java }\n");
    // `main` alone names `app.cycle`, which only the flavor's source set holds.
    write(
        &root,
        "app/src/main/kotlin/app/main/Used.kt",
        "package app.main\n\nimport app.cycle.Cycle\n\nclass Used(val cycle: Cycle? = null)\n",
    );
    write(
        &root,
        "app/src/flavorOne/kotlin/app/cycle/Cycle.kt",
        "package app.cycle\n\nimport app.main.Used\n\nclass Cycle(val used: Used)\n",
    );
    assert_eq!(keys(&root, &[]), NONE);
    // Read together, the two types name each other: a cycle of the modules and of the types.
    assert_eq!(
        keys(&root, &["--source-set", "flavorOne"]),
        [
            "module-cycle app::cycle,app::main",
            "tangle app::cycle::Cycle,app::main::Used"
        ]
    );
    let unknown = run(&root, &["--source-set", "nope"]);
    assert_eq!(unknown.code, Some(2));
    assert!(
        unknown.stderr.contains("--source-set nope"),
        "{}",
        unknown.stderr
    );

    let loose = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("languages")
        .join("loose-jvm");
    let _ = std::fs::remove_dir_all(&loose);
    write(
        &loose,
        "a/A.kt",
        "package a\n\nimport b.B\n\nclass A(val b: B? = null)\n",
    );
    write(
        &loose,
        "b/B.kt",
        "package b\n\nimport a.A\n\nclass B(val a: A? = null)\n",
    );
    assert_eq!(run(&loose, &[]).code, Some(2));
    // Either name takes the directory; the two types name each other, so it is a tangle too.
    let expected = [
        "module-cycle loose-jvm::a,loose-jvm::b",
        "tangle loose-jvm::a::A,loose-jvm::b::B",
    ];
    assert_eq!(keys(&loose, &["--language", "kotlin"]), expected);
    assert_eq!(keys(&loose, &["--language", "java"]), expected);
}
```


- [x] **Step 2: Run them to see them fail**

Run: `cargo test --release -- kotlin_and_java_report 2>&1 | tail -30`
Expected: FAIL: `no such file or directory` for `tests/fixtures/kt_module_cycle`.

- [x] **Step 3: Write the fixtures**

Kotlin, `module_cycle`:

`tests/fixtures/kt_module_cycle/netlib/build.gradle.kts`:

```kotlin
// A Gradle module. The linter reads no Gradle file but this one's name.
plugins { kotlin("jvm") }
```

`tests/fixtures/kt_module_cycle/netlib/src/main/kotlin/netlib/net/kinds/Stream.kt`:

```kotlin
package netlib.net.kinds

import netlib.net.socket.BACKLOG_MOST

class Stream(val backlog: Int, var pending: Int = 0) {
    companion object {
        fun open(backlog: Int): Stream? = if (backlog > BACKLOG_MOST) null else Stream(backlog)
    }

    fun accept(): Boolean {
        val room = pending < backlog
        if (room) {
            pending += 1
        }
        return room
    }
}
```

`tests/fixtures/kt_module_cycle/netlib/src/main/kotlin/netlib/net/socket/Socket.kt`:

```kotlin
package netlib.net.socket

import netlib.net.kinds.Stream

const val BACKLOG_MOST = 16

fun listen(backlog: Int): Stream? = Stream.open(backlog)
```

`tests/variants/kt_module_cycle/moved/netlib/src/main/kotlin/netlib/net/kinds/Stream.kt`:

```kotlin
package netlib.net.kinds

const val BACKLOG_MOST = 16

class Stream(val backlog: Int, var pending: Int = 0) {
    companion object {
        fun open(backlog: Int): Stream? = if (backlog > BACKLOG_MOST) null else Stream(backlog)
    }

    fun accept(): Boolean {
        val room = pending < backlog
        if (room) {
            pending += 1
        }
        return room
    }
}
```

`tests/variants/kt_module_cycle/moved/netlib/src/main/kotlin/netlib/net/socket/Socket.kt`:

```kotlin
package netlib.net.socket

import netlib.net.kinds.Stream

fun listen(backlog: Int): Stream? = Stream.open(backlog)
```

`tests/variants/kt_module_cycle/relayed/netlib/src/main/kotlin/netlib/net/kinds/Stream.kt`:

```kotlin
package netlib.net.kinds

import netlib.net.limits.backlogMost

class Stream(val backlog: Int, var pending: Int = 0) {
    companion object {
        fun open(backlog: Int): Stream? = if (backlog > backlogMost()) null else Stream(backlog)
    }

    fun accept(): Boolean {
        val room = pending < backlog
        if (room) {
            pending += 1
        }
        return room
    }
}
```

`tests/variants/kt_module_cycle/relayed/netlib/src/main/kotlin/netlib/net/limits/Limits.kt`:

```kotlin
package netlib.net.limits

import netlib.net.socket.BACKLOG_MOST

fun backlogMost(): Int = BACKLOG_MOST
```

`tests/variants/kt_module_cycle/for_tests/`: the two files of `moved`, and

`tests/variants/kt_module_cycle/for_tests/netlib/src/test/kotlin/netlib/net/KindsTest.kt`:

```kotlin
package netlib.net

import netlib.net.kinds.Stream
import netlib.net.socket.listen

fun stream(): Stream = listen(1) ?: error("closed")
```

Java, `module_cycle`. Java has no constant and no function outside a type, so the socket package is two types: an interface for the constant and a class for the function.

`tests/fixtures/java_module_cycle/netlib/build.gradle`:

```groovy
// A Gradle module. The linter reads no Gradle file but this one's name.
plugins { java }
```

`tests/fixtures/java_module_cycle/netlib/src/main/java/netlib/net/kinds/Stream.java`:

```java
package netlib.net.kinds;

import static netlib.net.socket.SocketLimits.BACKLOG_MOST;

public final class Stream {
    private final int backlog;
    private int pending;

    private Stream(int backlog) {
        this.backlog = backlog;
        this.pending = 0;
    }

    public static Stream open(int backlog) {
        return backlog > BACKLOG_MOST ? null : new Stream(backlog);
    }

    public boolean accept() {
        boolean room = pending < backlog;
        if (room) {
            pending += 1;
        }
        return room;
    }
}
```

`tests/fixtures/java_module_cycle/netlib/src/main/java/netlib/net/socket/SocketLimits.java`:

```java
package netlib.net.socket;

public interface SocketLimits {
    int BACKLOG_MOST = 16;
}
```

`tests/fixtures/java_module_cycle/netlib/src/main/java/netlib/net/socket/Sockets.java`:

```java
package netlib.net.socket;

import netlib.net.kinds.Stream;

public final class Sockets {
    private Sockets() {}

    public static Stream listen(int backlog) {
        return Stream.open(backlog);
    }
}
```

`tests/variants/java_module_cycle/moved/netlib/src/main/java/netlib/net/kinds/Stream.java`:

```java
package netlib.net.kinds;

public final class Stream {
    private static final int BACKLOG_MOST = 16;

    private final int backlog;
    private int pending;

    private Stream(int backlog) {
        this.backlog = backlog;
        this.pending = 0;
    }

    public static Stream open(int backlog) {
        return backlog > BACKLOG_MOST ? null : new Stream(backlog);
    }

    public boolean accept() {
        boolean room = pending < backlog;
        if (room) {
            pending += 1;
        }
        return room;
    }
}
```

`tests/variants/java_module_cycle/moved/netlib/src/main/java/netlib/net/socket/Sockets.java`:

```java
package netlib.net.socket;

import netlib.net.kinds.Stream;

public final class Sockets {
    private Sockets() {}

    public static Stream listen(int backlog) {
        return Stream.open(backlog);
    }
}
```

`tests/variants/java_module_cycle/relayed/netlib/src/main/java/netlib/net/kinds/Stream.java`:

```java
package netlib.net.kinds;

import static netlib.net.limits.Backlog.backlogMost;

public final class Stream {
    private final int backlog;
    private int pending;

    private Stream(int backlog) {
        this.backlog = backlog;
        this.pending = 0;
    }

    public static Stream open(int backlog) {
        return backlog > backlogMost() ? null : new Stream(backlog);
    }

    public boolean accept() {
        boolean room = pending < backlog;
        if (room) {
            pending += 1;
        }
        return room;
    }
}
```

`tests/variants/java_module_cycle/relayed/netlib/src/main/java/netlib/net/limits/Backlog.java`:

```java
package netlib.net.limits;

import static netlib.net.socket.SocketLimits.BACKLOG_MOST;

public final class Backlog {
    private Backlog() {}

    public static int backlogMost() {
        return BACKLOG_MOST;
    }
}
```

`tests/variants/java_module_cycle/for_tests/`: the two files of `moved`, and

`tests/variants/java_module_cycle/for_tests/netlib/src/test/java/netlib/net/KindsTest.java`:

```java
package netlib.net;

import netlib.net.kinds.Stream;
import netlib.net.socket.Sockets;

public final class KindsTest {
    public static Stream stream() {
        return Sockets.listen(1);
    }
}
```

Kotlin, `clean`:

`tests/fixtures/kt_clean/clean/build.gradle.kts`: the same two lines as `kt_module_cycle`'s.

`tests/fixtures/kt_clean/clean/src/main/kotlin/clean/kinds/Ready.kt`:

```kotlin
package clean.kinds

class Ready private constructor() {
    companion object {
        fun new(): Ready = Ready()
    }
}
```

`tests/fixtures/kt_clean/clean/src/main/kotlin/clean/socket/datagram/Datagram.kt`:

```kotlin
package clean.socket.datagram

import clean.kinds.Ready

fun send(): Ready = Ready.new()
```

`tests/fixtures/kt_clean/clean/src/main/kotlin/clean/socket/Socket.kt`:

```kotlin
package clean.socket

import clean.kinds.Ready
import clean.socket.datagram.send

fun sendNow(): Ready = send()
```

Java, `clean`:

`tests/fixtures/java_clean/clean/build.gradle`: the same two lines as `java_module_cycle`'s.

`tests/fixtures/java_clean/clean/src/main/java/clean/kinds/Ready.java`:

```java
package clean.kinds;

public final class Ready {
    private Ready() {}

    public static Ready newReady() {
        return new Ready();
    }
}
```

`tests/fixtures/java_clean/clean/src/main/java/clean/socket/datagram/Datagram.java`:

```java
package clean.socket.datagram;

import clean.kinds.Ready;

public final class Datagram {
    private Datagram() {}

    public static Ready send() {
        return Ready.newReady();
    }
}
```

`tests/fixtures/java_clean/clean/src/main/java/clean/socket/Socket.java`:

```java
package clean.socket;

import clean.kinds.Ready;
import clean.socket.datagram.Datagram;

public final class Socket {
    private Socket() {}

    public static Ready sendNow() {
        return Datagram.send();
    }
}
```

- [x] **Step 4: Run the tests**

Run: `cargo test --release --test languages 2>&1 | tail -40`
Expected: PASS, with `kotlin_and_java_report_what_rust_reports_for_the_same_code`, `a_long_kotlin_or_java_file_and_a_wide_directory_are_reported` and `a_source_set_is_read_when_named_..` among them. If a fixture reports a lint the Rust fixture does not, print the run's output: the test's panic message holds the keys and the report; find which name was resolved that should not have been, and fix the walker or the resolver, never the expected keys.

What the keys of the fixtures hold, by mutation of the resolver: a rebuilt front end without its explicit imports fails this test, and so does one without the names of the same package; a front end that drops every `Type.member` still passes it, since a module cycle needs one resolved name between two packages, and that rule is the table's unit tests' to hold.

- [x] **Step 5: Commit**

```bash
cargo fmt
git add tests
git commit -m "Write the module_cycle and clean fixtures in Kotlin and Java"
```

### Task 1.11: Format, lints, the whole suite, the tool on itself

**Files:** none new

- [x] **Step 1: Run everything CI runs**

```bash
cargo fmt --check
cargo clippy --release --all-targets --locked -- -D warnings 2>&1 | tail -40
cargo test --release --locked 2>&1 | tail -15
cargo run --release --locked 2>&1 | tail -3
```

Expected: `fmt` prints nothing; clippy prints nothing; every test passes but the 19 of `tests/end_to_end.rs`, which need `rust-analyzer` (see the top of this plan); the run on the tool's own code ends with `rust-analyzer is not on PATH`, as it did before this plan.

If clippy objects to code this plan wrote, take its suggestion. If anything else reports a Gradle module in this repository, the JVM detection found one that it should not: it must find none, since `tests/fixtures` is skipped. `tests/variants` holds Kotlin and Java files with no Gradle module of their own: `auto` leaves them alone, as no project's.

- [x] **Step 2: Commit**

```bash
git add -A
git commit -m "Take clippy's word for the Kotlin and Java front end"
git push
```

Commit only if something changed. In the execution clippy had nothing to say of the front end, `fmt` was clean, and the one change was a line's wording: the index of a run spoke of Gradle modules where a project with no Gradle file is one too. Run on its own repository with `--language kotlin`, the tool takes the repository for one loose project of the Kotlin and Java files under `tests/`, and reports it `ok`; with `auto` it finds no Gradle module there, as `tests/fixtures` is skipped.

### Task 1.12: The yardstick, and the stage's report

**Files:**
- Create: `docs/measurements/2026-11-28-stage-1.md`

- [x] **Step 1: Run the tool on the yardstick, cold**

With the directory behind a variable, the command names no HAL path. A call that does name one is stopped by `hal-guard` until it has printed its seven chunks; repeat the identical call.

```bash
cd /Users/a-starch/work/project/oss/deslop-please && cargo build --release 2>&1 | tail -3
rm -rf /Users/a-starch/work/project/oss/deslop-spike/cache
cd "$YARDSTICK"
START=$(python3 -c 'import time; print(time.time())')
XDG_CACHE_HOME=/Users/a-starch/work/project/oss/deslop-spike/cache /Users/a-starch/work/project/oss/deslop-please/target/release/deslop-please > /Users/a-starch/work/project/oss/deslop-spike/stage-1.txt 2>&1
echo "exit $? in $(python3 -c "import time; print(round(time.time() - $START, 2))") s"
```

Expected: the first line of `stage-1.txt` says `indexing N Kotlin and Java files of M Gradle modules`, with N near 392 and M near 5. The run reads `main` and the test source sets both, the tests as test code, and leaves out the modules that have no Kotlin or Java file in them. Exit 1.

- [x] **Step 2: Read the numbers against criteria 1 to 3**

- **Criterion 1**, a cold run under 5 seconds: the `in .. s` the command prints.
- **Criterion 2**, the share of files with error nodes: the lines `warn()` prints at the end of `stage-1.txt`, which name each file. To name the syntax that did not parse, add `eprintln!("{}", tree.root_node().to_sexp())` to `read` in `src/languages/tree/mod.rs`, delete the cache directory as Step 1 does (the probe runs only when the index is rebuilt), run once, find the `ERROR` node and its parent's kind, and remove the line again. Criterion 2 counts Kotlin files, as the spec words it; write both numbers, Kotlin alone and Kotlin and Java together.
- **Criterion 3**, every `module-cycle` finding true: for each one, read its `= note:` lines, open the files, and check that each use is a name in code and not a declaration, a parameter or a local. Record every finding with true or false and why.

- [x] **Step 3: Write the report**

The spec leaves one question for this stage: whether a module's report strips the package prefix that all of its files share. Read a cycle's report on the yardstick, where the packages share a long prefix, and decide it in the report's last sections.

`docs/measurements/2026-11-28-stage-1.md`:

```markdown
# Stage 1: module-cycle on the yardstick

Date: 2026-11-28. Tool: `deslop-please` on branch `kotlin-java`, cold cache,
tree-sitter 0.27.2, tree-sitter-kotlin-ng 1.1.0, tree-sitter-java 0.23.5. The
yardstick is a private Android code base: seven Gradle modules, 782 source
files, 193 of them in `main`. Only numbers are written here.

## What this stage declares

Types, their methods and constructors, top-level functions, `const` properties
and `static final` fields with a literal value, and the entries of an enum.
Properties and other fields are not declared yet, so `field-leak` cannot fire.

## Criterion 1: time

| Measure | Value |
| --- | --- |
| Cold run, `main` and the test source sets of every module with sources | T s |

## Criterion 2: files that parse

| Measure | Value |
| --- | --- |
| Files, `main` and test source sets | N (Kotlin N1, Java N2) |
| Modules with sources | M |
| Files with error nodes | K of N (P%); K1 of N1 Kotlin files (P1%) |

Files with error nodes, and what does not parse in them:

- `src/main/.../X.kt`: 2 error nodes (the node's kind and its parent's, never the code)

## Criterion 3: the cycles

Cycles found: C. Checked by hand: all.

| Cycle | True or false, and why |
| --- | --- |
| 1 | true: ... |

## Other lints on the yardstick

For the record, not a criterion: tangle T, shallow-module S, wide-directory W,
long-file L.

## The spec's open question

Whether a module's report strips the package prefix that all of its files
share. Decision, from the reports above: DECISION, and why in one sentence.

## What is left for stage 2

What the check found unresolved that resolution should have found: the kinds
of use, with counts.
```

- [x] **Step 4: Commit, push, and stop for the user**

```bash
cd /Users/a-starch/work/project/oss/deslop-please
git add docs/measurements/2026-11-28-stage-1.md
git commit -m "Record stage 1 on the yardstick"
git push
```

Report to the user: the three numbers, the cycles with their verdicts, and that stage 1 is done. Stages 2 to 4 get their own plans from this report; do not start them.

---

## What this plan leaves out, on purpose

- Fields, properties and their reads and writes: stage 3.
- Inheritance, receivers typed by what they are initialized from, `tangle` and `shallow-module` fixtures: stages 2 and 3.
- `README.md` and `docs/languages.md`: stage 4, with the pull request to the port.
- Any file of the yardstick in the repository: never.

Known limits of the text reader, which stage 1's result does not depend on. Later plans pick them up:

- A Kotlin function with an expression body (`fun size() = items.size`) has no body for `body`, so such an accessor is not recognized. Stage 2 decides whether `body` reads `=`, or the walker supplies the body.
- Java writes a field's type before its name (`private int head;`), which `declared` does not read; `JVM_SCALARS` serves Kotlin's `size: Int`. Stage 3, with fields.
- A Kotlin raw string that ends in a backslash before its closing quotes, and an `import` continued on its next line, are read wrong. Both are rare.
- The body of a Kotlin property's getter or setter opens no scope of locals: a name declared there is read as a use. The resolver leaves it alone, so it makes no edge.
- A `val` or `var` parameter of a Kotlin primary constructor is a property of its class. The Kotlin walker treats its name as a local, so a bare use of it is no use. Stage 3, with fields.
- Three `unreachable!` arms are kept right by the guard above them, in `file_module_path`, `is_test_file` and `is_test_module`.
- `mark_methods`'s arm for the two languages has no unit test of its own: no test of this plan builds a model from a hand-made index.
- The line of `build` that lets a document choose its own syntax (Task 1.2) changes nothing yet: every arm of the text reader groups Kotlin with Java, so no test can see the line removed. The spec asks for it, and it first shows when an arm tells the two languages apart, in stage 3 with Java field types; the test for it belongs there.
- Test code is what the `test`, `androidTest` and `test*` source sets hold, as the spec said when the stage ran. Resolved on 2026-11-29, below.

## What stage 1 already reports, for the next plan

Stage 1 resolves type names, bare names, `this.member`, and `Type.member` chains, so the lints run on more than cycles:

- `tangle` is reported, on types that name each other in a circle: the source-set test of Task 1.10 expects one.
- `shallow-module` can be reported, on a package whose resolved functions are used from outside; none of the fixtures shows one, and the yardstick shows S (in the stage 1 report).
- `field-leak` cannot be reported: no field that is not a constant is declared.

Stage 2's plan starts from this baseline, not from nothing.

## Added after the stage, on 2026-11-29

The user asked for two changes to source sets, and both are in the spec and the code:

- Every source set of a Gradle module is checked by default, each with `main` on its own, never two together. A module is a project per source set: `split` in `detect.rs`; the line of such a project is `app + demo (kotlin, java)`; a finding that `main` gives is reported once, since `run` drops the second of a kind and a key.
- Test source sets are those that start with `test` or `androidTest`, and those that end in `Test` or `Tests`. A test source set goes with the source set it is named after, `testDemo` with `demo`, or with `main`.
- `--source-set` narrows the run to the source sets named; `main` named alone gives what the run read during the stage.

The code blocks of Tasks 1.8, 1.9 and 1.10 show the source sets as the stage had them. The repository's code is the truth for what followed.

The first run of CI, on the pull request, found what no local run could: the tool on its own code reported a tangle, `Project::model` using `JvmBuild` and `JvmBuild::new` using `Project`. `model` takes the index's bytes now.

What the walkers handle that an earlier review got wrong: Java's try-with-resources names its variable in a `resource` node of its own, and an `instanceof` binding is the `name` of its `instanceof_expression`. The Java walker skips both as names and collects both as locals.

