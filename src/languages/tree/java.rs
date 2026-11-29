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
