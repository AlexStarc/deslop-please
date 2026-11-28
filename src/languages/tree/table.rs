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
