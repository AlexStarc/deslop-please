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
            "{TOOL}: indexing {} Kotlin and Java files of {} Gradle module{}",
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

/// What the index is built from: the front end's version and every file's
/// path and hash.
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
    format!("{}\n{}\n", tree::FRONT_END_VERSION, lines.join("\n"))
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
