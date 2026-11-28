//! The Kotlin and Java front end: tree-sitter reads every file, a symbol
//! table of the whole build is built from what the files declare, each name
//! the code writes is resolved against it or left alone, and the result is
//! written as a SCIP index for `model::from_scip`, as scip-python's is.
//! Nothing here runs a program or reads a file: the callers bring the texts.

mod java;
mod kotlin;
mod scip;
mod table;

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
}
