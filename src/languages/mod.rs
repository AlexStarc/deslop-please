//! The languages this tool reads, and the projects of each found where it
//! runs: a Cargo workspace through rust-analyzer, Python projects through
//! scip-python, TypeScript and JavaScript projects through scip-typescript,
//! Kotlin and Java Gradle modules through the front end of `tree`.
mod detect;
mod index;
mod jvm;
mod tree;

use std::fmt;
use std::path::{Path, PathBuf};

use crate::configuration::Configuration;
use crate::model::{self, Model, Syntax};
use crate::workspace::Workspace;
use crate::{Error, indexing, scip};

pub use detect::detect;
pub use jvm::JvmBuild;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Language::Rust => "rust",
            Language::Python => "python",
            Language::TypeScript => "typescript",
            Language::JavaScript => "javascript",
            Language::Kotlin => "kotlin",
            Language::Java => "java",
        })
    }
}

/// A project of one language, found below where the run started.
pub struct Project {
    pub language: Language,
    /// Absolute.
    root: PathBuf,
    /// `root` relative to where the run started, `/`-separated, ending in
    /// `/`; empty for there, and for a Cargo workspace that holds it.
    prefix: String,
    /// Its source files, relative to `root`: those the model reads. Empty for
    /// Rust, whose files cargo knows.
    files: Vec<String>,
    /// The source set this project reads with `main`, when it is not `main`'s
    /// own project: a product flavor's or a build type's.
    source_set: Option<String>,
}

impl Project {
    /// `backend (python)`, `shop/api + demo (kotlin, java)`, or `. (rust)` where
    /// the run started.
    pub fn describe(&self) -> String {
        let place = self.prefix.trim_end_matches('/');
        let place = if place.is_empty() { "." } else { place };
        match self.source_set() {
            Some(source_set) => format!("{place} + {source_set} ({})", self.languages()),
            None => format!("{place} ({})", self.languages()),
        }
    }

    /// The source set read with `main` in this project, if it is not `main`'s own.
    pub fn source_set(&self) -> Option<&str> {
        self.source_set.as_deref()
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

    /// Its model, read from a fresh or cached index. `configuration` is
    /// cargo's, which only a Rust project takes; `jvm` is the run's index of
    /// every JVM file, which the Kotlin and Java projects share.
    pub fn model(&self, configuration: &Configuration, jvm: Option<&[u8]>) -> Result<Model, Error> {
        if self.language.is_jvm() {
            // The run builds one index before it checks the first module.
            let bytes = jvm.expect("the JVM projects' index is built before one is checked");
            let index = scip::read(bytes)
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
                let on_disk = self
                    .root
                    .join(path.strip_prefix(&self.prefix).unwrap_or(path));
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
        if self.language == Language::Rust {
            let workspace = Workspace::discover_in(&self.root)?;
            let bytes = indexing::index(&workspace, configuration)?;
            let index = scip::read(&bytes)
                .map_err(|e| Error::new(format!("rust-analyzer's index: {e}")))?;
            let mut model = model::build(&index, &workspace)?;
            for file in &mut model.files {
                file.path.insert_str(0, &self.prefix);
            }
            return Ok(model);
        }
        let name = self.name();
        let shown = self.describe();
        let bytes = index::index(self.language, &self.root, &self.files, &name, &shown)?;
        let index = scip::read(&bytes)
            .map_err(|e| Error::new(format!("{}'s index: {e}", self.language)))?;
        let read = |path: &str| {
            let on_disk = self.root.join(path);
            std::fs::read_to_string(&on_disk)
                .map_err(|e| Error::new(format!("{}: {e}", on_disk.display())))
        };
        let syntax = match self.language {
            Language::Python => Syntax::Python,
            _ => Syntax::Script,
        };
        let model = model::build_from_scip(&index, syntax, &name, &self.prefix, &self.files, read)?;
        if model.files.is_empty() && !self.files.is_empty() {
            return Err(Error::new(format!(
                "{}: the {} indexer indexed none of its {} source files; check that its \
                 tsconfig.json or pyproject.toml includes them",
                self.describe(),
                self.language,
                self.files.len()
            )));
        }
        Ok(model)
    }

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
}

fn directory_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || "project".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// `name` under `[project]` or `[tool.poetry]`.
fn pyproject_name(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut section = "";
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line;
        } else if (section == "[project]" || section == "[tool.poetry]")
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "name"
        {
            let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
            return (!value.is_empty()).then(|| value.to_owned());
        }
    }
    None
}

fn package_json_name(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let name = json["name"].as_str()?;
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TOOL;

    #[test]
    fn languages_are_named_on_the_command_line_as_they_are_shown() {
        for language in [
            Language::Rust,
            Language::Python,
            Language::TypeScript,
            Language::JavaScript,
            Language::Kotlin,
            Language::Java,
        ] {
            assert_eq!(Language::parse(&language.to_string()), Ok(Some(language)));
        }
        assert_eq!(Language::parse("auto"), Ok(None));
        assert!(Language::parse("go").is_err());
    }

    #[test]
    fn a_pyproject_names_its_project_under_project_or_poetry() {
        let directory =
            std::env::temp_dir().join(format!("{TOOL}-pyproject-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("pyproject.toml");
        std::fs::write(
            &path,
            "[build-system]\nname = 'x'\n[project]\nname = \"api\"\n",
        )
        .unwrap();
        assert_eq!(pyproject_name(&path).as_deref(), Some("api"));
        std::fs::write(&path, "[tool.poetry]\nname='svc'\n").unwrap();
        assert_eq!(pyproject_name(&path).as_deref(), Some("svc"));
        std::fs::write(&path, "[tool.ruff]\nline-length = 1\n").unwrap();
        assert_eq!(pyproject_name(&path), None);
        std::fs::remove_dir_all(&directory).unwrap();
    }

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

    #[test]
    fn the_project_of_a_source_set_names_it_in_its_line() {
        let root = std::env::temp_dir().join(format!("{TOOL}-jvm-flavors-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for file in [
            "build.gradle",
            "src/main/kotlin/x/A.kt",
            "src/demo/kotlin/x/B.kt",
            "src/demo/java/x/C.java",
        ] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let lines: Vec<String> = detect(&root, None, &[])
            .unwrap()
            .into_iter()
            .map(|project| project.describe())
            .collect();
        // `main` first, then each source set with it; a source set's languages are its own, with `main`'s.
        assert_eq!(lines, [". (kotlin)", ". + demo (kotlin, java)"]);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
