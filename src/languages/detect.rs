//! Which projects, of which languages, are below the directory a run starts
//! in. One walk of the tree finds them by their manifests: `Cargo.toml`;
//! `pyproject.toml`, `setup.py`, `setup.cfg`, `requirements.txt` or `Pipfile`;
//! `package.json`, or `tsconfig.json` outside any `package.json` project. A
//! project of each family holds the source files below it, less those of a
//! project of the same family nested in it, so each package of a monorepo is
//! a project of its own. Dependencies, virtual environments, build output,
//! hidden directories, test data and generated files are no one's sources. A project
//! with no sources of its own, such as one whose only JavaScript is its tools'
//! configuration, is left out.
//!
//! A Cargo workspace around the start, as `cargo metadata` finds it, is the
//! Rust project, as it has always been; below the start, each outermost
//! `Cargo.toml` is one.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::{Language, Project};
use crate::Error;

/// Directories that hold no one's sources: dependencies, build output,
/// caches, and the test data that tests write projects into.
const SKIPPED: [&str; 16] = [
    "node_modules",
    "bower_components",
    "jspm_packages",
    "site-packages",
    "__pycache__",
    "__generated__",
    "target",
    "dist",
    "build",
    "out",
    "coverage",
    "htmlcov",
    "fixtures",
    "__fixtures__",
    "testdata",
    "__snapshots__",
];

const PYTHON_MANIFESTS: [&str; 5] = [
    "pyproject.toml",
    "setup.py",
    "setup.cfg",
    "requirements.txt",
    "Pipfile",
];

/// What says a directory is a Gradle module.
const GRADLE_MANIFESTS: [&str; 2] = ["build.gradle", "build.gradle.kts"];

/// The projects below `start`, of `language` or of every language. A Gradle
/// module is a project per source set: `main` with the tests that are no other
/// source set's, and each other source set with `main` and its own tests. Only
/// the source sets named in `source_sets` are read when any is named.
pub fn detect(
    start: &Path,
    language: Option<Language>,
    source_sets: &[String],
) -> Result<Vec<Project>, Error> {
    let mut found = Found::default();
    let rust_around = cargo_around(start);
    if rust_around {
        found.projects.push(Project {
            language: Language::Rust,
            root: start.to_owned(),
            prefix: String::new(),
            files: Vec::new(),
            source_set: None,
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
    // A Gradle module is a project per source set.
    projects = projects
        .into_iter()
        .flat_map(|project| {
            if project.language.is_jvm() {
                split(project, source_sets)
            } else {
                vec![project]
            }
        })
        .collect();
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
    // The sort is stable: a module keeps `main`'s project first, then its
    // source sets by name, as `split` lists them.
    projects.sort_by(|a, b| (&a.prefix, a.language).cmp(&(&b.prefix, b.language)));
    if projects.is_empty() {
        return Err(nothing_found(start, language));
    }
    Ok(projects)
}

/// Whether a Cargo workspace holds `start` among its sources: a `Cargo.toml`
/// in it or above it, with no directory between that holds no one's sources,
/// such as the workspace's own `target`.
fn cargo_around(start: &Path) -> bool {
    for directory in start.ancestors() {
        if directory.join("Cargo.toml").is_file() {
            return true;
        }
        let name = directory.file_name().map(|name| name.to_string_lossy());
        if name.is_some_and(|name| skipped_directory(&name, directory)) {
            return false;
        }
    }
    false
}

fn nothing_found(start: &Path, language: Option<Language>) -> Error {
    let manifests = match language {
        Some(Language::Rust) => "not inside a Cargo workspace".to_owned(),
        Some(language) => format!("no {language} source files below it"),
        None => "not inside a Cargo workspace, and no pyproject.toml, setup.py, setup.cfg, \
                 requirements.txt, Pipfile, package.json, tsconfig.json or build.gradle(.kts) \
                 with sources below it"
            .to_owned(),
    };
    Error::new(format!("{}: {manifests}", start.display()))
}

#[derive(Default)]
struct Found {
    /// By the index each was found at; a project's files are added as the
    /// walk passes them.
    projects: Vec<Project>,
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

impl Found {
    /// Adds the projects below `directory`, when `manifests` makes them, and
    /// the source files of each.
    fn walk(
        &mut self,
        start: &Path,
        directory: &Path,
        mut owners: Owners,
        manifests: bool,
    ) -> Result<(), Error> {
        let has = |name: &str| manifests && directory.join(name).is_file();
        if !owners.rust && has("Cargo.toml") {
            self.add(start, directory, Language::Rust);
            owners.rust = true;
        }
        if PYTHON_MANIFESTS.iter().any(|name| has(name)) {
            owners.python = Some(self.add(start, directory, Language::Python));
        }
        if has("package.json") || (owners.script.is_none() && has("tsconfig.json")) {
            owners.script = Some(self.add(start, directory, Language::JavaScript));
        }
        // A Gradle module: a project until a module nested in it starts.
        if GRADLE_MANIFESTS.iter().any(|name| has(name)) {
            owners.jvm = Some(self.add(start, directory, Language::Java));
        }
        let unreadable = |e| Error::new(format!("cannot read {}: {e}", directory.display()));
        let mut entries: Vec<_> = std::fs::read_dir(directory)
            .map_err(unreadable)?
            .collect::<Result<_, _>>()
            .map_err(unreadable)?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        // Which source sets its Gradle modules have, for `--source-set`.
        if owners.jvm.is_some() && directory.file_name().is_some_and(|name| name == "src") {
            self.source_sets.extend(
                entries
                    .iter()
                    .filter(|entry| entry.path().is_dir())
                    .map(|entry| entry.file_name().to_string_lossy().into_owned()),
            );
        }
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            // Not through symbolic links, which can loop.
            let file_type = entry.file_type().map_err(unreadable)?;
            let path = entry.path();
            if file_type.is_dir() {
                if !skipped_directory(&name, &path) {
                    self.walk(start, &path, owners, manifests)?;
                }
            } else if file_type.is_file() {
                self.add_file(&path, &name, owners);
            }
        }
        Ok(())
    }

    fn add(&mut self, start: &Path, root: &Path, language: Language) -> usize {
        self.projects.push(Project {
            language,
            root: root.to_owned(),
            prefix: prefix(start, root),
            files: Vec::new(),
            source_set: None,
        });
        self.projects.len() - 1
    }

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
            && !in_a_source_set(&parts)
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
}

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

/// Whether a Gradle module's file is under a source set's `java` or `kotlin`
/// directory, `src/<set>/java` or `src/<set>/kotlin`, whatever the source set.
fn in_a_source_set(parts: &[Cow<'_, str>]) -> bool {
    parts.len() >= 4 && &*parts[0] == "src" && matches!(&*parts[2], "java" | "kotlin")
}

/// The source set a file of a Gradle module is in: `src/<set>/java/..` reads `<set>`.
fn source_set_of(file: &str) -> &str {
    file.split('/').nth(1).unwrap_or("")
}

/// The projects a Gradle module is checked as. Each source set that is neither
/// `main` nor a test's is read with `main` on its own, never with another such
/// source set, since the same name may be declared in several of them. A test
/// source set goes with the source set it is named after, `testDemo` with
/// `demo`, or with `main` when it names none. When `selected` names source
/// sets, only theirs are read.
fn split(module: Project, selected: &[String]) -> Vec<Project> {
    let is_test = crate::model::is_test_source_set;
    let sets: BTreeSet<&str> = module
        .files
        .iter()
        .map(|file| source_set_of(file))
        .collect();
    let tests_of = |tests: &str| -> Option<String> {
        let named = tests
            .strip_prefix("androidTest")
            .or_else(|| tests.strip_prefix("test"))?;
        // `testDemo` names `demo`: the source set's own name, a small first letter.
        let mut letters = named.chars();
        let first = letters.next()?.to_ascii_lowercase();
        let named = format!("{first}{}", letters.as_str());
        (sets.contains(named.as_str()) && !is_test(&named)).then_some(named)
    };
    let project = |source_set: Option<String>, files: Vec<String>| Project {
        language: module.language,
        root: module.root.clone(),
        prefix: module.prefix.clone(),
        files,
        source_set,
    };
    let mut projects = Vec::new();
    // `main` with the tests that are nobody's, in the walk's order.
    let base: Vec<String> = module
        .files
        .iter()
        .filter(|file| {
            let set = source_set_of(file);
            set == "main" || (is_test(set) && tests_of(set).is_none())
        })
        .cloned()
        .collect();
    if !base.is_empty() {
        projects.push(project(None, base));
    }
    // Each other source set with `main` and its own tests, by name.
    for set in &sets {
        if *set == "main" || is_test(set) {
            continue;
        }
        if !selected.is_empty() && !selected.iter().any(|wanted| *wanted == *set) {
            continue;
        }
        let files: Vec<String> = module
            .files
            .iter()
            .filter(|file| {
                let of = source_set_of(file);
                of == "main" || of == *set || tests_of(of).as_deref() == Some(*set)
            })
            .cloned()
            .collect();
        projects.push(project(Some((*set).to_owned()), files));
    }
    projects
}

/// Whether `project` has sources of its own: files other than its tools'
/// configuration, `vite.config.ts` or `eslint.config.js`.
fn has_sources(project: &Project) -> bool {
    project.files.iter().any(|file| {
        let name = file.rsplit('/').next().unwrap_or(file);
        !name.contains(".config.") && name != "setup.py" && name != "conftest.py"
    })
}

fn skipped_directory(name: &str, path: &Path) -> bool {
    name.starts_with('.')
        || SKIPPED.contains(&name)
        // A virtual environment, whatever it is called.
        || path.join("pyvenv.cfg").is_file()
}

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

/// `x.d.ts`, `x.d.mts`: types only, mostly written by tools.
fn is_declaration(name: &str) -> bool {
    [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|end| name.ends_with(end))
}

/// Whether a tool wrote the file: by its name (`x.min.js`, `x_pb2.py`,
/// `x.generated.ts`), or by a marker in its first lines (`@generated`,
/// `DO NOT EDIT`, `auto-generated`).
fn generated(path: &Path, name: &str) -> bool {
    let by_name = name.contains(".min.")
        || name.contains(".generated.")
        || name.ends_with("_pb2.py")
        || name.ends_with("_pb2_grpc.py")
        || name.contains("_pb.")
        || name.contains(".pb.");
    by_name || head_says_generated(path)
}

fn head_says_generated(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 512];
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let read = file.read(&mut head).unwrap_or(0);
    let head = String::from_utf8_lossy(&head[..read]).to_lowercase();
    head.lines().take(5).any(|line| {
        line.contains("@generated")
            || line.contains("do not edit")
            || line.contains("auto-generated")
            || line.contains("autogenerated")
            || line.contains("code generated by")
    })
}

/// `root` relative to `start`, `/`-separated and ending in `/`; empty for `start`.
fn prefix(start: &Path, root: &Path) -> String {
    let relative: PathBuf = root
        .strip_prefix(start)
        .map(Path::to_owned)
        .unwrap_or_default();
    let parts: Vec<_> = relative
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!("{}/", parts.join("/"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "deslop-please-detect-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        for (path, text) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        root
    }

    fn found(root: &Path, language: Option<Language>) -> Vec<(String, Language, Vec<String>)> {
        detect(root, language, &[])
            .unwrap()
            .into_iter()
            .map(|p| (p.prefix, p.language, p.files))
            .collect()
    }

    #[test]
    fn a_monorepo_holds_a_project_per_package_and_skips_what_no_one_wrote() {
        let root = tree(
            "monorepo",
            &[
                ("backend/pyproject.toml", "[project]\nname='api'\n"),
                ("backend/app/main.py", "x = 1\n"),
                ("backend/app/schema_pb2.py", "y = 1\n"),
                ("backend/.venv/lib/site.py", ""),
                ("backend/venv/pyvenv.cfg", ""),
                ("backend/venv/lib/x.py", ""),
                ("frontend/package.json", "{}"),
                ("frontend/tsconfig.json", "{}"),
                ("frontend/next.config.js", ""),
                ("frontend/src/app/page.tsx", "export {}\n"),
                ("frontend/src/types.d.ts", ""),
                (
                    "frontend/src/gen.ts",
                    "// @generated by a tool\nexport {}\n",
                ),
                ("frontend/node_modules/react/index.js", ""),
                ("frontend/dist/out.js", ""),
                ("tools/package.json", "{}"),
                ("tools/eslint.config.js", ""),
                ("docs/figures.py", ""),
            ],
        );
        assert_eq!(
            found(&root, None),
            [
                (
                    "backend/".into(),
                    Language::Python,
                    vec!["app/main.py".into()]
                ),
                (
                    "frontend/".into(),
                    Language::TypeScript,
                    vec!["next.config.js".into(), "src/app/page.tsx".into()]
                ),
            ]
        );
        assert_eq!(found(&root, Some(Language::Python)).len(), 1);
        assert!(detect(&root, Some(Language::JavaScript), &[]).is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_nested_package_is_a_project_of_its_own_and_not_its_parents() {
        let root = tree(
            "nested",
            &[
                ("package.json", "{}"),
                ("index.js", ""),
                ("packages/ui/package.json", "{}"),
                ("packages/ui/button.js", ""),
                ("packages/ui/src/tsconfig.json", "{}"),
            ],
        );
        assert_eq!(
            found(&root, None),
            [
                ("".into(), Language::JavaScript, vec!["index.js".into()]),
                (
                    "packages/ui/".into(),
                    Language::JavaScript,
                    vec!["button.js".into()]
                ),
            ]
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_language_asked_for_by_name_needs_no_manifest() {
        let root = tree(
            "loose",
            &[
                ("scripts/run.py", ""),
                ("scripts/lib/util.py", ""),
                ("scripts/menu.js", ""),
            ],
        );
        assert!(detect(&root, None, &[]).is_err());
        assert!(detect(&root, Some(Language::TypeScript), &[]).is_err());
        assert_eq!(
            found(&root, Some(Language::Python)),
            [(
                "".into(),
                Language::Python,
                vec!["scripts/lib/util.py".into(), "scripts/run.py".into()]
            )]
        );
        assert_eq!(found(&root, Some(Language::JavaScript)).len(), 1);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_gradle_module_is_a_project_per_source_set_each_with_main_and_its_own_tests() {
        let root = tree(
            "gradle",
            &[
                ("app/build.gradle.kts", "plugins { java }\n"),
                ("app/src/main/java/com/x/A.kt", "package com.x\n"),
                ("app/src/main/kotlin/com/x/B.java", "package com.x\n"),
                ("app/src/main/res/values/strings.xml", ""),
                // A Kotlin file outside `java` or `kotlin` is no source.
                ("app/src/main/other/E.kt", "package com.x\n"),
                // A product flavor, and the tests that are named after it.
                ("app/src/demo/java/com/x/C.kt", "package com.x\n"),
                ("app/src/testDemo/java/com/x/DemoTest.kt", "package com.x\n"),
                ("app/src/test/java/com/x/ATest.kt", "package com.x\n"),
                ("app/src/androidTest/java/com/x/D.kt", "package com.x\n"),
                // A test source set that names no other source set: `main`'s.
                ("app/src/commonTest/kotlin/com/x/CT.kt", "package com.x\n"),
                ("app/build/generated/source/C.kt", "package com.x\n"),
                ("lib/build.gradle", "plugins { java }\n"),
                ("lib/src/main/java/com/y/Y.kt", "package com.y\n"),
                // A build type is a source set of its own.
                ("lib/src/debug/kotlin/com/y/Z.kt", "package com.y\n"),
                ("lib/src/preview/kotlin/com/y/P.kt", "package com.y\n"),
                ("only/build.gradle", "plugins { java }\n"),
                ("only/src/main/java/com/z/Z.java", "package com.z;\n"),
                // A module with no `main` at all.
                ("mini/build.gradle", "plugins { java }\n"),
                ("mini/src/demo/java/com/m/M.kt", "package com.m\n"),
            ],
        );
        let projects = |sets: &[String]| {
            detect(&root, None, sets)
                .unwrap()
                .into_iter()
                .map(|p| {
                    (
                        p.prefix.clone(),
                        p.source_set().map(str::to_owned),
                        p.language,
                        p.files.clone(),
                    )
                        .clone()
                })
                .collect::<Vec<_>>()
        };
        let app_main = || {
            vec![
                "src/main/java/com/x/A.kt".to_owned(),
                "src/main/kotlin/com/x/B.java".to_owned(),
            ]
        };
        let base_tests = || {
            vec![
                "src/androidTest/java/com/x/D.kt".to_owned(),
                "src/commonTest/kotlin/com/x/CT.kt".to_owned(),
                "src/test/java/com/x/ATest.kt".to_owned(),
            ]
        };
        let with = |mut files: Vec<String>, more: Vec<String>| {
            files.extend(more);
            let mut all = files;
            all.sort();
            all
        };
        // By default every source set is read, each with `main` on its own, never two together.
        // The tests go with the source set they are named after.
        assert_eq!(
            projects(&[]),
            [
                (
                    "app/".to_owned(),
                    None,
                    Language::Kotlin,
                    // In the walk's order: `androidTest`, `commonTest`, `main`, `test`.
                    vec![
                        "src/androidTest/java/com/x/D.kt".to_owned(),
                        "src/commonTest/kotlin/com/x/CT.kt".to_owned(),
                        "src/main/java/com/x/A.kt".to_owned(),
                        "src/main/kotlin/com/x/B.java".to_owned(),
                        "src/test/java/com/x/ATest.kt".to_owned(),
                    ]
                ),
                (
                    "app/".to_owned(),
                    Some("demo".to_owned()),
                    Language::Kotlin,
                    vec![
                        "src/demo/java/com/x/C.kt".to_owned(),
                        "src/main/java/com/x/A.kt".to_owned(),
                        "src/main/kotlin/com/x/B.java".to_owned(),
                        "src/testDemo/java/com/x/DemoTest.kt".to_owned(),
                    ]
                ),
                (
                    "lib/".to_owned(),
                    None,
                    Language::Kotlin,
                    vec!["src/main/java/com/y/Y.kt".to_owned()]
                ),
                (
                    "lib/".to_owned(),
                    Some("debug".to_owned()),
                    Language::Kotlin,
                    vec![
                        "src/debug/kotlin/com/y/Z.kt".to_owned(),
                        "src/main/java/com/y/Y.kt".to_owned()
                    ]
                ),
                // A module's source sets are its projects by name.
                (
                    "lib/".to_owned(),
                    Some("preview".to_owned()),
                    Language::Kotlin,
                    vec![
                        "src/main/java/com/y/Y.kt".to_owned(),
                        "src/preview/kotlin/com/y/P.kt".to_owned()
                    ]
                ),
                // With no `main`, the module is its other source set alone.
                (
                    "mini/".to_owned(),
                    Some("demo".to_owned()),
                    Language::Kotlin,
                    vec!["src/demo/java/com/m/M.kt".to_owned()]
                ),
                // A module is Java until a Kotlin file is found in it.
                (
                    "only/".to_owned(),
                    None,
                    Language::Java,
                    vec!["src/main/java/com/z/Z.java".to_owned()]
                ),
            ]
        );
        // `--source-set` narrows the run to the source sets named. The tests of a source set
        // left out are left out with it.
        let only_demo = [
            (
                "app/".to_owned(),
                None,
                Language::Kotlin,
                with(app_main(), base_tests()),
            ),
            (
                "app/".to_owned(),
                Some("demo".to_owned()),
                Language::Kotlin,
                vec![
                    "src/demo/java/com/x/C.kt".to_owned(),
                    "src/main/java/com/x/A.kt".to_owned(),
                    "src/main/kotlin/com/x/B.java".to_owned(),
                    "src/testDemo/java/com/x/DemoTest.kt".to_owned(),
                ],
            ),
            (
                "lib/".to_owned(),
                None,
                Language::Kotlin,
                vec!["src/main/java/com/y/Y.kt".to_owned()],
            ),
            (
                "mini/".to_owned(),
                Some("demo".to_owned()),
                Language::Kotlin,
                vec!["src/demo/java/com/m/M.kt".to_owned()],
            ),
            (
                "only/".to_owned(),
                None,
                Language::Java,
                vec!["src/main/java/com/z/Z.java".to_owned()],
            ),
        ];
        assert_eq!(projects(&["demo".to_owned()]), only_demo);
        // `main` named gives `main` alone with its tests, which is what the run read at first.
        assert_eq!(
            projects(&["main".to_owned()]),
            [
                (
                    "app/".to_owned(),
                    None,
                    Language::Kotlin,
                    with(base_tests(), app_main())
                ),
                (
                    "lib/".to_owned(),
                    None,
                    Language::Kotlin,
                    vec!["src/main/java/com/y/Y.kt".to_owned()]
                ),
                (
                    "only/".to_owned(),
                    None,
                    Language::Java,
                    vec!["src/main/java/com/z/Z.java".to_owned()]
                ),
            ]
        );
        // Either name keeps every project of the modules.
        assert_eq!(detect(&root, Some(Language::Java), &[]).unwrap().len(), 7);
        assert_eq!(detect(&root, Some(Language::Kotlin), &[]).unwrap().len(), 7);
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
}
