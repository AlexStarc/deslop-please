//! The index of every Kotlin and Java file of a run, built once and shared by
//! the Gradle modules it holds: the front end's symbol table must see the
//! whole build. Kept in the cache like the other indexers' indexes, and read
//! again when a source file or the front end changes.

use std::collections::BTreeSet;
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
        let files = files_of(projects)?;
        let modules: BTreeSet<&String> = files.iter().map(|(module, _, _)| module).collect();
        let modules = modules.len();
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

/// The files of the JVM projects, each once, in the projects' order: `main` is
/// read by every project of its module.
fn files_of(projects: &[Project]) -> Result<Vec<File>, Error> {
    let mut files: Vec<File> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for project in projects.iter().filter(|project| project.language.is_jvm()) {
        let module = project.name();
        for file in &project.files {
            let path = format!("{}{file}", project.prefix);
            if !seen.insert(path.clone()) {
                continue;
            }
            let on_disk = project.root.join(file);
            let text = std::fs::read_to_string(&on_disk)
                .map_err(|e| Error::new(format!("{}: {e}", on_disk.display())))?;
            files.push((module.clone(), path, text));
        }
    }
    Ok(files)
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
    fn a_file_is_indexed_once_however_many_projects_of_its_module_read_it() {
        let root =
            std::env::temp_dir().join(format!("{TOOL}-jvm-flavors-index-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for file in [
            "app/build.gradle",
            "app/src/main/kotlin/x/A.kt",
            "app/src/demo/kotlin/x/B.kt",
            "app/src/test/kotlin/x/ATest.kt",
        ] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "package x\n").unwrap();
        }
        let projects = super::super::detect(&root, None, &[]).unwrap();
        assert_eq!(projects.len(), 2);
        // `main` is read by both projects, and indexed once: in the walk's order, tests included.
        let files = files_of(&projects).unwrap();
        let paths: Vec<&str> = files.iter().map(|(_, path, _)| path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "app/src/main/kotlin/x/A.kt",
                "app/src/test/kotlin/x/ATest.kt",
                "app/src/demo/kotlin/x/B.kt"
            ]
        );
        std::fs::remove_dir_all(&root).unwrap();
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
