//! The Kotlin and Java front end: tree-sitter reads every file, a symbol
//! table of the whole build is built from what the files declare, each name
//! the code writes is resolved against it or left alone, and the result is
//! written as a SCIP index for `model::from_scip`, as scip-python's is.
//! Nothing here runs a program or reads a file: the callers bring the texts.

mod scip;
