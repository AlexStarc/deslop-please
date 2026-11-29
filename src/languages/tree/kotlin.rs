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
            receiver: None,
            call: false,
            inside_receiver: false,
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
