//! The Kotlin and Java front end: tree-sitter reads every file, a symbol
//! table of the whole build is built from what the files declare, each name
//! the code writes is resolved against it or left alone, and the result is
//! written as a SCIP index for `model::from_scip`, as scip-python's is.
//! Nothing here runs a program or reads a file: the callers bring the texts.

mod java;
mod kotlin;
mod scip;
mod table;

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

/// Raised whenever the resolver or a grammar changes, so that a changed
/// front end never reads an old index.
pub const FRONT_END_VERSION: u32 = 2;

/// Zero-based line and column, columns in UTF-16 code units as SCIP writes
/// them: `[start line, start column, end line, end column]`.
pub type Range = [u32; 4];

/// What a declared item is, in `scip.proto`'s numbering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Class,
    Enum,
    EnumMember,
    /// A property of a class or of an `object`, also one a primary
    /// constructor's `val` or `var` parameter declares, and a top-level one.
    Field,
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
            Kind::Field => 15,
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
    /// The type of what the names hang on, as the code names it: `Timers`
    /// for `timers.arm()` or `timers.list.first()`, where `timers` is a
    /// parameter or a local variable written `Timers` or made by `Timers()`.
    /// Then `path` holds the members alone.
    pub receiver: Option<Vec<(String, Range)>>,
    /// Written as what is called, `Tasks` in `Tasks()`: a type's name then
    /// stands for its constructor.
    pub call: bool,
    /// Written inside the lambda of a scope function, where a bare name may
    /// be the receiver's member: only a type's name called is resolved then,
    /// as the type's constructor.
    pub inside_receiver: bool,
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
            self.text[self.starts[line]..at]
                .chars()
                .map(char::len_utf16)
                .sum::<usize>()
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

    #[test]
    fn an_index_names_each_use_with_the_symbol_of_what_it_declares() {
        let sources = [
            Source {
                module: "netlib",
                path: "netlib/src/main/kotlin/netlib/net/kinds/Stream.kt",
                text: "package netlib.net.kinds\n\nimport netlib.net.socket.BACKLOG_MOST\n\nclass Stream {\n    val most: Int = 16\n\n    companion object {\n        fun open(backlog: Int): Stream? = if (backlog > BACKLOG_MOST) null else Stream(backlog)\n    }\n}\n",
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
        // A property is written with `scip.proto`'s number for a field.
        let stream = &read.documents[0];
        let property = stream
            .symbols
            .iter()
            .find(|information| {
                information.symbol == "deslop-jvm kotlin netlib 0 `netlib.net.kinds`/Stream#most."
            })
            .unwrap();
        assert_eq!(property.kind, 15);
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

    /// The model the lints read, of Kotlin files of the module `inv`: the
    /// front end's index read by the port's decoder.
    fn model(texts: &[&str]) -> crate::model::Model {
        let paths: Vec<String> = (0..texts.len())
            .map(|at| format!("src/main/kotlin/File{at}.kt"))
            .collect();
        let sources: Vec<Source> = texts
            .iter()
            .zip(&paths)
            .map(|(text, path)| Source {
                module: "inv",
                path,
                text,
            })
            .collect();
        let indexed = index(&sources);
        assert!(indexed.unparsed.is_empty(), "{:?}", indexed.unparsed);
        let index = crate::scip::read(&indexed.bytes).unwrap();
        let files: Vec<String> = index
            .documents
            .iter()
            .map(|document| document.path.to_string())
            .collect();
        // The project's syntax is Java's, as a module asked for by that name
        // is read with: each Kotlin document reads its own.
        crate::model::build_from_scip(
            &index,
            crate::model::Syntax::Java,
            "inv",
            "",
            &files,
            // Each document's text, as the run reads it from its file.
            |path| {
                let at = paths.iter().position(|known| known == path).unwrap();
                Ok(texts[at].to_owned())
            },
        )
        .unwrap()
    }

    /// The item called `name`.
    fn item(model: &crate::model::Model, name: &str) -> crate::model::ItemId {
        let at = model
            .items
            .iter()
            .position(|item| item.name == name)
            .unwrap_or_else(|| panic!("no item {name}"));
        crate::model::ItemId::new(at)
    }

    /// Package and declaration of every reference starting at this token.
    fn targets<'a>(document: &crate::scip::Document<'a>, line: u32, column: u32) -> Vec<&'a str> {
        document
            .occurrences
            .iter()
            .filter(|occurrence| {
                let start = occurrence.range.start;
                !occurrence.definition && (start.line, start.column) == (line, column)
            })
            .map(|occurrence| {
                occurrence
                    .symbol
                    .strip_prefix("deslop-jvm kotlin inv 0 ")
                    .unwrap()
            })
            .collect()
    }

    #[test]
    fn members_resolve_on_the_full_written_receiver_type() {
        let indexed = index(&[
            Source {
                module: "inv",
                path: "Timers.kt",
                text: "package net.queue\nclass Timers {\n    fun arm() {}\n}\n",
            },
            Source {
                module: "inv",
                path: "Use.kt",
                text: "package inv
class Timers {
    fun arm() {}
}
class Request {
    fun build() {}
    class Builder {
        fun build() {}
    }
}
fun run(clock: net.queue.Timers, builder: Request.Builder, others: List<Timers>) {
    clock.arm()
    builder.build()
    others.forEach { clock ->
        clock.arm()
    }
    clock.arm()
}
",
            },
        ]);
        assert!(indexed.unparsed.is_empty(), "{:?}", indexed.unparsed);
        let decoded = crate::scip::read(&indexed.bytes).unwrap();
        let doc = &decoded.documents[1];
        assert_eq!(targets(doc, 11, 10), ["`net.queue`/Timers#`arm`()."]);
        assert_eq!(targets(doc, 12, 12), ["`inv`/Request#Builder#`build`()."]);
        // The lambda parameter hides the outer clock. Its type may be unknown.
        let inner = targets(doc, 14, 14);
        assert!(
            inner.iter().all(|&name| name == "`inv`/Timers#`arm`()."),
            "{inner:?}"
        );
        assert_eq!(targets(doc, 16, 10), ["`net.queue`/Timers#`arm`()."]);
    }

    #[test]
    fn a_superconstructor_call_distinguishes_type_and_value_arguments() {
        let indexed = index(&[Source {
            module: "inv",
            path: "Derived.kt",
            text: "package inv\nclass Task(id: Int)\nopen class Base<T>(value: T)\nclass Derived : Base<Task>(Task(1))\n",
        }]);
        assert!(indexed.unparsed.is_empty(), "{:?}", indexed.unparsed);
        let decoded = crate::scip::read(&indexed.bytes).unwrap();
        let doc = &decoded.documents[0];
        assert_eq!(targets(doc, 3, 16), ["`inv`/Base#`<constructor>`()."]);
        assert_eq!(targets(doc, 3, 21), ["`inv`/Task#"]);
        assert_eq!(targets(doc, 3, 27), ["`inv`/Task#`<constructor>`()."]);
    }

    #[test]
    fn apply_changes_this_but_also_and_let_keep_the_enclosing_receiver() {
        let indexed = index(&[Source {
            module: "inv",
            path: "Queue.kt",
            text: "package inv
class Queue {
    fun push() {}
}
class Host {
    fun push() {}
    fun run(queue: Queue) {
        queue.apply {
            this.push()
        }
        queue.also {
            push()
        }
        queue.let {
            this.push()
        }
    }
}
",
        }]);
        assert!(indexed.unparsed.is_empty(), "{:?}", indexed.unparsed);
        let decoded = crate::scip::read(&indexed.bytes).unwrap();
        let doc = &decoded.documents[0];
        // Leaving the receiver unresolved is safe; pointing at Host.push is not.
        let apply = targets(doc, 8, 17);
        assert!(
            apply.iter().all(|&name| name == "`inv`/Queue#`push`()."),
            "{apply:?}"
        );
        assert_eq!(targets(doc, 11, 12), ["`inv`/Host#`push`()."]);
        assert_eq!(targets(doc, 14, 17), ["`inv`/Host#`push`()."]);
    }

    #[test]
    fn the_model_reads_a_kotlin_expression_body_as_a_function_s_body() {
        use crate::model::{ItemKind, Wrapper};
        let model = model(&[
            "package inv\n\nclass Store(private val most: Int) {\n    private val keys = mutableListOf<Int>()\n\n    fun limit(): Int = most\n\n    fun twice(): Int = most * 2\n\n    fun count(): Int = keys.size\n\n    fun size(): Int = count()\n}\n",
        ]);
        // A parameter of a primary constructor that is `val` is a field, and a method is a function.
        assert_eq!(
            model.items[item(&model, "Store::most").index()].kind,
            ItemKind::Field
        );
        assert_eq!(
            model.items[item(&model, "Store::limit").index()].kind,
            ItemKind::Function
        );
        // A body that only names a field of its class is an accessor of it.
        let most = item(&model, "Store::most");
        assert_eq!(
            model.wrappers.get(&item(&model, "Store::limit")),
            Some(&Wrapper::Accessor {
                lent: Vec::new(),
                copied: vec![most],
                to_read: true,
            })
        );
        // One that computes is no wrapper, one that reaches into a field is no
        // accessor, and one that only calls another function forwards to it.
        assert!(!model.wrappers.contains_key(&item(&model, "Store::twice")));
        let count = item(&model, "Store::count");
        let keys = item(&model, "Store::keys");
        assert!(!model.wrappers.contains_key(&count));
        assert!(
            model
                .references
                .iter()
                .any(|reference| { reference.holder == Some(count) && reference.item == keys })
        );
        assert_eq!(
            model.wrappers.get(&item(&model, "Store::size")),
            Some(&Wrapper::Forwarder {
                target: item(&model, "Store::count"),
                fields: Vec::new(),
            })
        );
    }

    #[test]
    fn a_type_s_name_called_is_its_constructor_to_the_model() {
        use crate::graph::Graph;
        use crate::model::ItemKind;
        let model = model(&[
            "package inv\n\nclass Store(private val most: Int) {\n    fun limit(): Int = most\n}\n\nfun run(): Int {\n    val store = Store(8)\n    return store.limit()\n}\n",
        ]);
        let constructor = item(&model, "Store::<constructor>");
        // A constructor makes an instance and takes none.
        assert_eq!(model.items[constructor.index()].kind, ItemKind::Function);
        assert!(!model.items[constructor.index()].takes_self);
        assert!(model.items[item(&model, "Store::limit").index()].takes_self);
        let run = item(&model, "run");
        let used_by = |name: &str| {
            let used = item(&model, name);
            model
                .references
                .iter()
                .any(|reference| reference.item == used && reference.holder == Some(run))
        };
        // `Store(8)` uses the constructor, and `store.limit()` the method: its
        // type is what made `store`.
        assert!(used_by("Store::<constructor>"));
        assert!(used_by("Store::limit"));
        assert!(!used_by("Store"));
        // A call of an accessor that only copies a scalar is a read of it.
        let graph = Graph::new(&model);
        assert!(
            graph
                .uses
                .iter()
                .any(|usage| usage.item == item(&model, "Store::most") && usage.copies)
        );
    }
}
