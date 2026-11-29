//! What a Kotlin file declares, imports and names, read from its tree.
//! Every `identifier` outside a `package` line, an `import` and the names of
//! declarations is a use: a bare name, or the names of `a.b.c` in order.
//! Parameters, local variables and lambda parameters are no uses. A member
//! written after one of them is a use of the member alone, on the type
//! written for it, `Timers`, or made for it by a constructor, `Timers()`. A
//! name written bare inside the lambda of `apply`, `run` or `with` may be
//! the receiver's member: it is read with a mark that says so, and resolved
//! only when it is a type's name that is called.

use std::collections::{HashMap, HashSet};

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

/// The functions of Kotlin whose lambda has a receiver: in `apply`, `run` and
/// `with` the lambda's `this` is the value. A name written bare inside such a
/// lambda may be the receiver's member, which the walk cannot tell until it
/// reads what a call returns. In `also`, `let` and `forEach` the value is the
/// lambda's parameter, and a bare name is read as anywhere else.
const SCOPE_FUNCTIONS: [&str; 3] = ["apply", "run", "with"];

/// A type as the code names it: `Timers`, or `net` and `queue` and `Timers`.
type Written = Vec<(String, Range)>;

/// What a scope declares: the type of each of its names, `None` for one of no
/// known type. A type's body opens a scope of its own, and no name is looked
/// for past it: a nested type sees no parameter of the type around it.
#[derive(Default)]
struct Frame {
    names: HashMap<String, Option<Written>>,
    body_of_a_type: bool,
    plain_parameters: HashSet<String>,
}

pub fn read<'a>(text: &'a str, tree: &tree_sitter::Tree, lines: &Lines<'a>) -> Facts {
    let root = tree.root_node();
    let mut walker = Walker {
        text,
        lines,
        facts: Facts::default(),
        types: Vec::new(),
        objects: Vec::new(),
        locals: Vec::new(),
        typed: Vec::new(),
        call: false,
        receiver_scope: false,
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
    /// For each scope entered, what it declares, in order: a name enters its
    /// scope where it is declared, and hides a name of the same spelling in a
    /// scope around it.
    typed: Vec<Frame>,
    /// Whether the name being read is written as what is called: `Tasks` in
    /// `Tasks()`.
    call: bool,
    /// Whether the name being read is written inside the lambda of `apply`,
    /// `run` or `with`, where it may be the receiver's member.
    receiver_scope: bool,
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
            call: self.call,
            inside_receiver: !member && self.receiver_scope,
        });
    }

    /// A type's path, which no local shadows and no receiver's member can
    /// be: written as what is called, `Base(tasks)`, it is the constructor's.
    fn use_type(&mut self, path: Vec<(String, Range)>) {
        if path.is_empty() {
            return;
        }
        self.facts.uses.push(Use {
            path,
            member: false,
            enclosing: self.types.clone(),
            receiver: None,
            call: self.call,
            inside_receiver: false,
        });
    }

    /// A member of what a parameter or a local variable of the type
    /// `receiver` holds: `arm` in `timers.arm()`, where `timers` is `Timers`.
    fn use_on(&mut self, receiver: Written, path: Vec<(String, Range)>) {
        self.facts.uses.push(Use {
            path,
            member: false,
            enclosing: self.types.clone(),
            receiver: Some(receiver),
            call: false,
            inside_receiver: false,
        });
    }

    /// `Tasks(id)`, `p.Tasks(id)`, `Tasks<Int>(id)`: the name called is read
    /// as one written as a call, then what it takes. A call of a scope
    /// function hands its lambda a receiver.
    fn call(&mut self, node: Node) {
        let parts = all_children(node);
        let taken = parts
            .iter()
            .position(|part| {
                matches!(
                    part.kind(),
                    "value_arguments" | "type_arguments" | "annotated_lambda"
                )
            })
            .unwrap_or(parts.len());
        // `run { .. }` called on its own has no receiver.
        let scopes = self.callee_name(&parts[..taken]).is_some_and(|name| {
            SCOPE_FUNCTIONS.contains(&name)
                && (name != "run" || taken != 1 || parts[0].kind() != "identifier")
        });
        self.call = true;
        for part in &parts[..taken] {
            self.visit(*part);
        }
        // What it takes is no callee, `make(Store)`, and the call is read: the
        // mark ends here. A callee that is a call itself is visited by the
        // navigation that hangs on it, which keeps its own mark.
        self.call = false;
        for part in &parts[taken..] {
            if scopes {
                self.receiver_argument(*part);
            } else {
                self.visit(*part);
            }
        }
    }

    /// The name a callee is called by: `apply` in `x.apply { .. }`.
    fn callee_name<'n>(&self, callee: &[Node<'n>]) -> Option<&'text str> {
        let last = callee.last()?;
        let name = match last.kind() {
            // `x.apply { .. }`
            "navigation_expression" => all_children(*last)
                .into_iter()
                .rfind(|child| child.kind() == "identifier"),
            // `with(x) { .. }`: the call is the callee's own, and takes the lambda after it.
            "call_expression" => {
                return all_children(*last)
                    .first()
                    .and_then(|first| self.callee_name(&[*first]));
            }
            "identifier" => Some(*last),
            _ => None,
        }?;
        Some(self.text(name))
    }

    /// Only the lambda gets the receiver. In `with(queue, { ... })`,
    /// `queue` is evaluated in the caller's scope.
    fn receiver_argument(&mut self, node: Node) {
        match node.kind() {
            "annotated_lambda" | "lambda_literal" => {
                let before = self.receiver_scope;
                self.receiver_scope = true;
                self.visit(node);
                self.receiver_scope = before;
            }
            "value_arguments" => {
                for argument in all_children(node) {
                    self.receiver_argument(argument);
                }
            }
            "value_argument" if let Some(lambda) = self.named(node, "lambda_literal") => {
                self.receiver_argument(lambda);
            }
            _ => self.visit(node),
        }
    }

    /// Visits the children of `node` in a scope of their own, which starts
    /// with the names `locals` and the types `typed`.
    fn scope(
        &mut self,
        node: Node,
        locals: HashSet<String>,
        typed: HashMap<String, Option<Written>>,
    ) {
        self.locals.push(locals);
        self.typed.push(Frame {
            names: typed,
            ..Frame::default()
        });
        self.children(node);
        self.typed.pop();
        self.locals.pop();
    }

    /// Visits the children of `node` in the scope of a type's body.
    fn type_body(&mut self, node: Node, skip: &[Node]) {
        self.typed.push(Frame {
            body_of_a_type: true,
            ..Frame::default()
        });
        self.except(node, skip);
        self.typed.pop();
    }

    /// The type of the parameter or local variable called as the node `name`
    /// is, in the scopes around it up to its type's body. A name declared
    /// with no type is of none, whatever a scope around it says.
    fn receiver(&self, name: Node) -> Option<Written> {
        let site = name;
        let name = self.text(name);
        for frame in self.typed.iter().rev() {
            if frame.plain_parameters.contains(name) {
                // A plain constructor parameter is available in initializers and
                // delegation arguments, but not in methods or property accessors.
                let mut parent = site.parent();
                while let Some(node) = parent {
                    match node.kind() {
                        "function_declaration" | "secondary_constructor" | "getter" | "setter" => {
                            return None;
                        }
                        "class_declaration" => break,
                        _ => parent = node.parent(),
                    }
                }
            }
            match frame.names.get(name) {
                Some(written) => return written.clone(),
                None if frame.body_of_a_type => return None,
                None => {}
            }
        }
        None
    }

    /// Remembers the name declared at `node` as of the type written for it,
    /// `timers: Timers`, or of none.
    fn typed_as(&mut self, node: Node) {
        if let Some(name) = self.first_name(node) {
            let name = self.text(name).to_owned();
            let written = self.written(node);
            if let Some(frame) = self.typed.last_mut() {
                frame.names.insert(name, written);
            }
        }
    }

    /// The type written for what the node declares, as the code names it:
    /// `Timers` in `timers: Timers?`, a nullable type being its type. Nothing
    /// where none is written, nor for a function's type, nor for a `vararg`,
    /// whose members are an array's.
    fn written(&self, node: Node) -> Option<Written> {
        if self.is_vararg(node) {
            return None;
        }
        let type_ = self.type_of(node)?;
        let user = if type_.kind() == "nullable_type" {
            self.named(type_, "user_type")?
        } else {
            type_
        };
        (user.kind() == "user_type").then(|| self.type_path(user))
    }

    /// The type written for what the node declares, as the grammar writes it.
    fn type_of<'n>(&self, node: Node<'n>) -> Option<Node<'n>> {
        all_children(node).into_iter().find(|child| {
            matches!(
                child.kind(),
                "user_type" | "nullable_type" | "function_type"
            )
        })
    }

    /// Whether a parameter `node` is written `vararg`, whose members are an
    /// array's and not its type's. The grammar writes the modifiers of a
    /// parameter in a node of their own, before it.
    fn is_vararg(&self, node: Node) -> bool {
        node.prev_named_sibling().is_some_and(|modifiers| {
            modifiers.kind() == "parameter_modifiers"
                && all_children(modifiers).into_iter().any(|modifier| {
                    modifier.kind() == "parameter_modifier" && self.text(modifier) == "vararg"
                })
        })
    }

    /// The names of the type `node` writes, each with where it is written.
    fn type_path(&self, node: Node) -> Written {
        all_children(node)
            .into_iter()
            .filter(|child| child.kind() == "identifier")
            .map(|child| (self.text(child).to_owned(), self.range(child)))
            .collect()
    }

    /// Whether what the node declares is of a function's type, `(Int) -> Unit`,
    /// nullable or in parentheses or both.
    fn holds_function(&self, node: Node) -> bool {
        let Some(type_) = self.type_of(node) else {
            return false;
        };
        let type_ = self.unwrapped(type_, "nullable_type");
        let type_ = self.unwrapped(type_, "parenthesized_type");
        type_.kind() == "function_type"
    }

    /// What a type of the kind `wrapper` holds, its one named child; any
    /// other type is itself.
    fn unwrapped<'n>(&self, type_: Node<'n>, wrapper: &str) -> Node<'n> {
        if type_.kind() != wrapper {
            return type_;
        }
        all_children(type_)
            .into_iter()
            .find(|child| child.is_named())
            .unwrap_or(type_)
    }

    /// The type made by the first value of the declaration at `node`, when
    /// that is a call of a bare name: `Tasks` in `val tasks = Tasks()`. What
    /// a call of a longer path makes is not read: `Tasks.builder()` makes
    /// whatever `builder` returns.
    fn constructed(&self, node: Node) -> Option<Written> {
        // Destructuring binds components, not the constructed object. An
        // explicit type annotation also takes precedence over the initializer.
        let variable = self.named(node, "variable_declaration")?;
        if self.type_of(variable).is_some() {
            return None;
        }
        let parts = all_children(node);
        let call = parts
            .iter()
            .position(|part| part.kind() == "=")
            .and_then(|at| parts.get(at + 1))?;
        if call.kind() != "call_expression" {
            return None;
        }
        let callee = all_children(*call)
            .into_iter()
            .find(|child| child.kind() == "identifier")?;
        if self
            .locals
            .iter()
            .any(|names| names.contains(self.text(callee)))
        {
            return None;
        }
        Some(vec![(self.text(callee).to_owned(), self.range(callee))])
    }

    /// The `variable_declaration` nodes that declare a lambda's parameters:
    /// each on its own, or under a `multi_variable_declaration`, as a
    /// destructuring's are.
    fn lambda_declarations<'n>(&self, parameters: Node<'n>) -> Vec<Node<'n>> {
        all_children(parameters)
            .into_iter()
            .flat_map(|child| {
                if child.kind() == "multi_variable_declaration" {
                    all_children(child)
                } else {
                    vec![child]
                }
            })
            .filter(|declaration| declaration.kind() == "variable_declaration")
            .collect()
    }

    /// The names a `for` loop's variable takes: one, `for (task in tasks)`,
    /// or a destructuring's, `for ((key, value) in pairs)`.
    fn loop_names(&self, node: Node) -> Vec<String> {
        let declarations: Vec<Node> = match (
            self.named(node, "variable_declaration"),
            self.named(node, "multi_variable_declaration"),
        ) {
            (Some(one), _) => vec![one],
            (None, Some(multi)) => all_children(multi)
                .into_iter()
                .filter(|declaration| declaration.kind() == "variable_declaration")
                .collect(),
            (None, None) => Vec::new(),
        };
        declarations
            .iter()
            .filter_map(|declaration| self.first_name(*declaration))
            .map(|name| self.text(name).to_owned())
            .collect()
    }

    /// Whether a parameter of a primary constructor declares a property: it is
    /// written `val` or `var`.
    fn declares_property(&self, parameter: Node) -> bool {
        all_children(parameter)
            .iter()
            .any(|child| !child.is_named() && matches!(self.text(*child), "val" | "var"))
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
            "call_expression" => self.call(node),
            // `class Holder : Base(tasks)`: a call of the supertype's constructor.
            "constructor_invocation" => {
                let before = self.call;
                self.call = true;
                if let Some(type_) = self.named(node, "user_type") {
                    self.visit(type_);
                }
                self.call = false;
                if let Some(arguments) = self.named(node, "value_arguments") {
                    self.visit(arguments);
                }
                self.call = before;
            }
            // A block of statements is a scope of its own: what it declares
            // is seen inside it and no further.
            "block" => self.scope(node, HashSet::new(), HashMap::new()),
            // `for (task in tasks) { .. }`: the loop's variable is a name of
            // the loop alone, of no known type.
            "for_statement" => {
                let names = self.loop_names(node);
                let typed = names.into_iter().map(|name| (name, None)).collect();
                self.typed.push(Frame {
                    names: typed,
                    ..Frame::default()
                });
                self.children(node);
                self.typed.pop();
            }
            // `when (val x = other) { .. }`: `x` is a name of the `when` alone,
            // of no known type.
            "when_expression"
                if let Some(subject) = self.named(node, "when_subject")
                    && let Some(variable) = self.named(subject, "variable_declaration")
                    && let Some(name) = self.first_name(variable) =>
            {
                let typed = HashMap::from([(self.text(name).to_owned(), None)]);
                self.typed.push(Frame {
                    names: typed,
                    ..Frame::default()
                });
                self.children(node);
                self.typed.pop();
            }
            "class_parameter" => {
                // `class Store(val table: Table)`: a `val` or `var` parameter declares a property.
                if let Some(name) = self
                    .first_name(node)
                    .filter(|_| self.declares_property(node))
                {
                    self.declare(name, Kind::Field, node, false);
                }
                // What hangs on the parameter in the class's body is a member of its type.
                self.typed_as(node);
                self.without_names(node);
            }
            "parameter" => {
                // `timers: Timers`: what hangs on the parameter is a member of `Timers`.
                // A parameter of a function's type is no name of the scope.
                if node
                    .parent()
                    .is_some_and(|parent| parent.kind() == "function_value_parameters")
                {
                    self.typed_as(node);
                }
                self.without_names(node);
            }
            "type_parameter" | "type_constraint" | "variable_declaration" | "type_alias" => {
                self.without_names(node)
            }
            // `catch (e: IOException) { .. }`: `e` is of that type, in the block alone.
            "catch_block" => self.caught(node),
            // The body of a property's accessor.
            "getter" | "setter" => self.accessor(node),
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
                // `it` is the parameter a lambda names none for. The others
                // are named here, and not left to the scope around: a lambda
                // is written where no scope collects names, as in the
                // arguments of a supertype's constructor call.
                let mut names = HashSet::from(["it".to_owned()]);
                let mut typed = HashMap::from([("it".to_owned(), None)]);
                if let Some(parameters) = self.named(node, "lambda_parameters") {
                    typed.clear();
                    names.clear();
                    let declarations = self.lambda_declarations(parameters);
                    for declaration in declarations {
                        if let Some(name) = self.first_name(declaration) {
                            // `{ item: Timers -> .. }`: the type is a use, and
                            // is the parameter's.
                            names.insert(self.text(name).to_owned());
                            typed.insert(self.text(name).to_owned(), self.written(declaration));
                            self.without_names(declaration);
                        }
                    }
                }
                self.scope(node, names, typed);
            }
            "anonymous_function" => {
                let locals = self.locals_in(node);
                self.scope(node, locals, HashMap::new());
            }
            // An `init { .. }` block: statements of a class's body, with locals of their own.
            "anonymous_initializer" => {
                let locals = self.locals_in(node);
                self.scope(node, locals, HashMap::new())
            }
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
        let constructor = self.named(node, "primary_constructor");
        let skip: Vec<Node> = [Some(name), self.named(node, "type_parameters")]
            .into_iter()
            .flatten()
            .collect();
        self.types.push(self.text(name).to_owned());
        self.objects.push(false);
        // A written primary constructor is a function of the class, as a secondary one is.
        // Its name is the word `constructor`, or the class's name where the word is left out.
        if let Some(constructor) = constructor {
            let written = all_children(constructor)
                .into_iter()
                .find(|child| child.kind() == "constructor")
                .unwrap_or(name);
            self.declare_as(
                "<constructor>",
                self.range(written),
                Kind::Constructor,
                self.range(constructor),
                false,
            );
        }
        // The plain parameters of the primary constructor are named without a
        // qualifier by property initializers and `init` blocks; a `val` or
        // `var` one is a property, which the class's own members give.
        let mut parameters = HashSet::new();
        if let Some(constructor) =
            constructor.and_then(|constructor| self.named(constructor, "class_parameters"))
        {
            for parameter in all_children(constructor) {
                if parameter.kind() == "class_parameter"
                    && !self.declares_property(parameter)
                    && let Some(parameter_name) = self.first_name(parameter)
                {
                    parameters.insert(self.text(parameter_name).to_owned());
                }
            }
        }
        self.locals.push(parameters.clone());
        self.typed.push(Frame {
            plain_parameters: parameters,
            body_of_a_type: true,
            ..Frame::default()
        });
        self.except(node, &skip);
        self.typed.pop();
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
        self.type_body(node, &skip);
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
        self.type_body(node, &skip);
        self.objects.pop();
        self.types.pop();
    }

    fn enum_entry(&mut self, node: Node) {
        let Some(name) = self.first_name(node) else {
            return self.children(node);
        };
        self.declare(name, Kind::EnumMember, node, false);
        let skip = [name];
        // An entry with a body is a type's body of its own.
        self.type_body(node, &skip);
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
        self.typed.push(Frame::default());
        self.except(node, &skip);
        self.typed.pop();
        self.locals.pop();
    }

    fn property(&mut self, node: Node) {
        // A destructuring declaration declares several: `val (key, value) = pair`.
        let declarations: Vec<Node> = match self.named(node, "multi_variable_declaration") {
            Some(multi) => all_children(multi)
                .into_iter()
                .filter(|declaration| declaration.kind() == "variable_declaration")
                .collect(),
            None => self
                .named(node, "variable_declaration")
                .into_iter()
                .collect(),
        };
        let name = declarations
            .first()
            .and_then(|declaration| self.first_name(*declaration));
        // A property of a file or of a class is an item, and a local variable
        // is none. A `const` is a constant: of a class only with a value that
        // is one literal, which the model then knows to be a scalar. A
        // property of a function's type is a function. Every other is a field.
        let item = node.parent().is_some_and(|parent| {
            matches!(
                parent.kind(),
                "source_file" | "class_body" | "enum_class_body"
            )
        });
        if let Some(name) = name {
            let declared = if self.modifier(node, "property_modifier", "const") {
                (self.types.is_empty() || self.literal_value(node)).then_some(Kind::Constant)
            } else if declarations
                .first()
                .is_some_and(|declaration| self.holds_function(*declaration))
            {
                Some(Kind::Function)
            } else {
                Some(Kind::Field)
            };
            if item && let Some(kind) = declared {
                self.declare(name, kind, node, false);
            }
        }
        // The names are no uses, which `variable_declaration` sees to. The
        // type, the first value, the delegate and the accessors are visited,
        // inside a scope that holds the locals of its value.
        self.scope(node, self.locals_in(node), HashMap::new());
        // A local variable's type is known once it is declared, not in its
        // own first value: the type written for it, or the one a constructor
        // call makes, and none where neither is read.
        if !item {
            let typed: Vec<(String, Option<Written>)> = declarations
                .iter()
                .filter_map(|declaration| {
                    let name = self.first_name(*declaration)?;
                    Some((
                        self.text(name).to_owned(),
                        self.written(*declaration)
                            .or_else(|| self.constructed(node)),
                    ))
                })
                .collect();
            if let Some(frame) = self.typed.last_mut() {
                frame.names.extend(typed);
            }
        }
    }

    /// `catch (e: IOException) { .. }`: the type is a use, and `e` is of that
    /// type, in the block alone. Its name the scope around collected.
    fn caught(&mut self, node: Node) {
        let names: Vec<Node> = all_children(node)
            .into_iter()
            .filter(|child| child.kind() == "identifier")
            .collect();
        let mut typed = HashMap::new();
        if let (Some(name), Some(type_)) = (names.first().copied(), self.named(node, "user_type")) {
            typed.insert(self.text(name).to_owned(), Some(self.type_path(type_)));
        }
        self.typed.push(Frame {
            names: typed,
            ..Frame::default()
        });
        self.except(node, &names);
        self.typed.pop();
    }

    /// The body of a getter or a setter: a scope of its own, whose names are
    /// the parameter the setter names and the backing `field`. What the block
    /// declares the property's scope collected. A setter written without its
    /// parameter list keeps no body in the tree.
    fn accessor(&mut self, node: Node) {
        let mut names: HashSet<String> = all_children(node)
            .into_iter()
            .filter(|child| child.kind() == "identifier")
            .map(|child| self.text(child).to_owned())
            .collect();
        names.insert("field".to_owned());
        self.scope(node, names, HashMap::new());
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
        // `!store.insert(..)` and `(tasks).wake()`: what the parentheses or
        // the `!` hold is the base.
        while matches!(base.kind(), "unary_expression" | "parenthesized_expression")
            && let Some(inner) = all_children(base)
                .into_iter()
                .find(|child| child.is_named())
        {
            base = inner;
        }
        match base.kind() {
            // `timers.arm()`: a member of the parameter's or the local
            // variable's type, and nothing when the name stands alone.
            "identifier"
                if !path.is_empty()
                    && let Some(written) = self.receiver(base) =>
            {
                self.use_on(written, path)
            }
            "identifier" => {
                path.insert(0, (self.text(base).to_owned(), self.range(base)));
                self.use_(path, false);
            }
            // `this.items`: a member of the class, named on its own, unless
            // `this` is the receiver of a lambda of `apply`, `run` or `with`.
            "this_expression" if path.len() == 1 => {
                if !self.receiver_scope {
                    self.use_(path, true);
                }
            }
            // `foo().bar`, `super.bar`, `this.a.b`: the base is visited, the
            // members are left alone. The base is no callee: `super<Base>.flush()`
            // names a type.
            _ => {
                let before = self.call;
                self.call = false;
                self.visit(base);
                self.call = before;
            }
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
            self.use_type(path);
        }
        // What the type names as arguments is no callee: `Base<Task>(task)`.
        let before = self.call;
        self.call = false;
        for argument in arguments {
            self.visit(argument);
        }
        self.call = before;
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
                _ => {}
            }
            stack.extend(all_children(current));
        }
        names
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
    fn a_file_declares_its_types_constructors_methods_properties_constants_and_enum_entries() {
        let facts = facts(
            "package net.queue\n\nconst val MOST = 16\n\nenum class State { IDLE, PAID }\n\nclass Queue(private val limit: Int) {\n    companion object {\n        fun of(limit: Int): Queue = Queue(limit)\n    }\n\n    constructor() : this(0)\n\n    fun push(task: Int): Boolean = task < limit\n}\n\nfun listen(limit: Int): Queue = Queue.of(limit)\n\nclass Base constructor(x: Int)\n",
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
        // A written primary constructor comes right after its class, and a
        // `val` parameter of it is a property.
        assert_eq!(
            declared(&facts),
            [
                ("MOST".to_owned(), Kind::Constant),
                ("State".to_owned(), Kind::Enum),
                ("State::IDLE".to_owned(), Kind::EnumMember),
                ("State::PAID".to_owned(), Kind::EnumMember),
                ("Queue".to_owned(), Kind::Class),
                ("Queue::<constructor>".to_owned(), Kind::Constructor),
                ("Queue::limit".to_owned(), Kind::Field),
                ("Queue::Companion".to_owned(), Kind::Class),
                ("Queue::Companion::of".to_owned(), Kind::StaticMethod),
                ("Queue::<constructor>".to_owned(), Kind::Constructor),
                ("Queue::push".to_owned(), Kind::Method),
                ("listen".to_owned(), Kind::Function),
                ("Base".to_owned(), Kind::Class),
                ("Base::<constructor>".to_owned(), Kind::Constructor),
            ]
        );
        // Where the word `constructor` is written, there the primary
        // constructor is named, and it is whole from the word on.
        let explicit = &facts.declarations[13];
        assert_eq!(
            (explicit.name, explicit.whole),
            ([18, 11, 18, 22], [18, 11, 18, 30])
        );
        // Where a name is written, and the whole declaration: `const val MOST = 16` is line 2.
        let most = &facts.declarations[0];
        assert_eq!((most.name, most.whole), ([2, 10, 2, 14], [2, 0, 2, 19]));
        // The primary constructor is named where its class is, where the word
        // `constructor` is left out, and is whole its parameters.
        let primary = &facts.declarations[5];
        assert_eq!(
            (primary.name, primary.whole),
            ([6, 6, 6, 11], [6, 11, 6, 35])
        );
        let limit = &facts.declarations[6];
        assert_eq!((limit.name, limit.whole), ([6, 24, 6, 29], [6, 12, 6, 34]));
        assert!(facts.declarations[7].companion);
        // A declaration over lines, from its keyword to its brace; and a method with a body of one line.
        let companion = &facts.declarations[7];
        assert_eq!(
            (companion.name, companion.whole),
            ([7, 4, 7, 13], [7, 4, 9, 5])
        );
        let push = &facts.declarations[10];
        assert_eq!((push.name, push.whole), ([13, 8, 13, 12], [13, 4, 13, 47]));
    }

    #[test]
    fn names_are_uses_and_declarations_are_not() {
        let facts = facts(
            "package net.app\n\nimport net.queue.Queue\nimport net.util.*\nimport net.log.Log as L\n\nclass App(val queue: Queue) {\n    fun run(task: Int) {\n        val copy = queue\n        Config(size = 1)\n        L.info(task)\n        State.IDLE\n        this.hashCode()\n        Queue::class\n        emptyList<String>()\n        runtime.Limit.MAX\n    }\n}\n",
        );
        // `size`, the name of an argument, is no use. A navigation of two
        // steps is one use. `queue` is a property of the class, so the code
        // names it.
        assert_eq!(
            names(&facts),
            [
                "Queue",
                "queue",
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
        // Where a used name is written, in which types, and that it is no
        // member: `Config` is on line 9.
        let config = &facts.uses[2];
        assert_eq!(config.path, [("Config".to_owned(), [9, 8, 9, 14])]);
        assert!(!config.member);
        assert_eq!(config.enclosing, ["App"]);
        // What is called is read as a call, `Config(..)`, and a name alone is not.
        assert!(config.call);
        assert!(!facts.uses[1].call);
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
        // `item` and `it` are no uses. `feed` is written inside the lambda of
        // `forEach`, whose value is the lambda's parameter and no receiver:
        // it is a use as anywhere else, and carries no mark.
        assert_eq!(names(&facts), ["list.forEach", "feed", "list.map"]);
        assert!(!facts.uses.iter().any(|use_| use_.inside_receiver));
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
                ("Broken::x".to_owned(), Kind::Field),
                ("Broken::ok".to_owned(), Kind::Method)
            ]
        );
    }

    #[test]
    fn a_const_is_a_constant_a_property_of_a_function_s_type_a_function_and_every_other_property_a_field()
     {
        let facts = facts(
            "package p\n\nval version = 1\nconst val MOST = 16\nconst val GREETING = \"a\" + \"b\"\nval handler: (Int) -> Unit = {}\n\nenum class Kind {\n    A,\n    B;\n\n    val label: String = name\n}\n\nclass Holder {\n    companion object {\n        const val LEAST = 1\n        const val NAME = \"a\" + \"b\"\n    }\n\n    val limit = 16\n    var late: Int? = null\n    val onClick: () -> Unit = {}\n    var onEdit: (() -> Unit)? = null\n}\n",
        );
        // A const of a class is declared only when its value is one literal;
        // the other declares nothing, as no text says it is a scalar. A
        // top-level const is a constant whatever its value.
        assert_eq!(
            declared(&facts),
            [
                ("version".to_owned(), Kind::Field),
                ("MOST".to_owned(), Kind::Constant),
                ("GREETING".to_owned(), Kind::Constant),
                ("handler".to_owned(), Kind::Function),
                ("Kind".to_owned(), Kind::Enum),
                ("Kind::A".to_owned(), Kind::EnumMember),
                ("Kind::B".to_owned(), Kind::EnumMember),
                ("Kind::label".to_owned(), Kind::Field),
                ("Holder".to_owned(), Kind::Class),
                ("Holder::Companion".to_owned(), Kind::Class),
                ("Holder::Companion::LEAST".to_owned(), Kind::Constant),
                ("Holder::limit".to_owned(), Kind::Field),
                ("Holder::late".to_owned(), Kind::Field),
                ("Holder::onClick".to_owned(), Kind::Function),
                ("Holder::onEdit".to_owned(), Kind::Function),
            ]
        );
    }

    #[test]
    fn a_type_alias_name_a_type_parameter_a_caught_error_and_a_lambda_s_parameter_name_no_item() {
        let facts = facts(
            "package p\n\ntypealias Table<K, V> = Map<K, V>\n\nval plain = listOf(1).map { item -> item.toString() }\n\nval safe = try {\n    load()\n} catch (e: Exception) {\n    e.message\n}\n\nclass Holder {\n    init {\n        try {\n            start()\n        } catch (e: Exception) {\n            e.message\n        }\n    }\n}\n\nfun run() {\n    try {\n        close()\n    } catch (e: Exception) {\n        e.message\n    }\n}\n",
        );
        // A lambda, a `try` or an `init` block outside every function keeps
        // the names of its own.
        assert_eq!(
            names(&facts),
            [
                "Map",
                "K",
                "V",
                "listOf",
                "load",
                "Exception",
                "message",
                "start",
                "Exception",
                "message",
                "close",
                "Exception",
                "message"
            ]
        );
        // The caught error is no use, and a member written after it is one
        // on the type written for it.
        let caught: Vec<_> = facts
            .uses
            .iter()
            .filter(|use_| use_.path[0].0 == "message")
            .map(|use_| {
                use_.receiver
                    .as_ref()
                    .map(|receiver| (receiver[0].0.as_str(), receiver[0].1))
            })
            .collect();
        assert_eq!(
            caught,
            [
                Some(("Exception", [8, 12, 8, 21])),
                Some(("Exception", [16, 20, 16, 29])),
                Some(("Exception", [25, 16, 25, 25]))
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

    /// Every use as the names it writes, the type of its receiver if it has
    /// one, and whether it is written as what is called.
    fn readings(facts: &Facts) -> Vec<(String, String, bool)> {
        facts
            .uses
            .iter()
            .map(|use_| {
                let names = |path: &[(String, Range)]| {
                    path.iter()
                        .map(|(name, _)| name.as_str())
                        .collect::<Vec<_>>()
                        .join(".")
                };
                (
                    names(&use_.path),
                    use_.receiver.as_deref().map_or(String::new(), names),
                    use_.call,
                )
            })
            .collect()
    }

    #[test]
    fn a_member_written_after_a_parameter_or_a_local_variable_is_a_use_on_the_type_written_or_made_for_it()
     {
        let facts = facts(
            "package p\n\nimport q.Timers\nimport q.Tasks\n\nfun run(id: Int, timers: Timers?, block: (Int) -> Unit, vararg names: String, bare: Task, list: List<Task>, onEach: (item: Task) -> Unit, others: List<Other>, pair: Pair<Other, Other>, pairs: List<Pair<Other, Other>>, builder: Request.Builder, clock: net.queue.Timers): Int {\n    val tasks = Tasks()\n    var late: Timers\n    late = Timers()\n    late.arm(1, 2)\n    val copy = late\n    tasks.spawn(id, timers)\n    timers.arm(id, 10)\n    !tasks.wake(id)\n    (tasks).wake(id)\n    tasks.list.first()\n    block(1)\n    names.size\n    bare.wake()\n    if (id > 0) {\n        val tasks = Timers()\n        tasks.arm(1, 2)\n    }\n    tasks.wake(id)\n    val made = make()\n    made.arm(1, 2)\n    val typed = Box<Task>()\n    val notMade = Tasks.Companion\n    notMade.arm(1, 2)\n    val built = Tasks.builder()\n    built.build()\n    make(Tasks)\n    val same: Timers = others.first()\n    same.arm(1, 2)\n    run {\n        val timers = others.first()\n        timers.wake(1, 2)\n    }\n    for (timers in others) {\n        timers.wake(1, 2)\n    }\n    run {\n        val (timers, other) = pair\n        timers.wake(1, 2)\n    }\n    when (val timers = others.first()) {\n        else -> timers.wake(1, 2)\n    }\n    others.forEach { timers -> timers.wake(1, 2) }\n    pairs.forEach { (timers, second) -> timers.wake(1, 2) }\n    for ((timers, second) in pairs) {\n        timers.wake(1, 2)\n    }\n    builder.build()\n    clock.arm(1, 2)\n    timers.arm(1, 2)\n    list.forEach { item: Timers ->\n        val copy = item\n        item.arm(1, 2)\n    }\n    list.forEach { item -> item.hashCode() }\n    list.forEach { it.hashCode() }\n    try {\n        load()\n    } catch (e: IOException) {\n        e.message\n        log(e)\n    }\n    return id\n}\n",
        );
        assert_eq!(facts.errors, 0, "the file parses");
        assert_eq!(
            readings(&facts),
            [
                // The types of the parameters.
                ("Timers".to_owned(), "".to_owned(), false),
                ("Task".to_owned(), "".to_owned(), false),
                ("List".to_owned(), "".to_owned(), false),
                ("Task".to_owned(), "".to_owned(), false),
                // The parameter of the function's type.
                ("Task".to_owned(), "".to_owned(), false),
                ("List".to_owned(), "".to_owned(), false),
                ("Other".to_owned(), "".to_owned(), false),
                ("Pair".to_owned(), "".to_owned(), false),
                ("Other".to_owned(), "".to_owned(), false),
                ("Other".to_owned(), "".to_owned(), false),
                ("List".to_owned(), "".to_owned(), false),
                ("Pair".to_owned(), "".to_owned(), false),
                ("Other".to_owned(), "".to_owned(), false),
                ("Other".to_owned(), "".to_owned(), false),
                // A type written nested, and one written from its package: each one path.
                ("Request.Builder".to_owned(), "".to_owned(), false),
                ("net.queue.Timers".to_owned(), "".to_owned(), false),
                // `Tasks()` is a call of a type's name, and `late` is written `Timers`.
                ("Tasks".to_owned(), "".to_owned(), true),
                ("Timers".to_owned(), "".to_owned(), false),
                ("Timers".to_owned(), "".to_owned(), true),
                // The type written for a local is read from what hangs on it.
                ("arm".to_owned(), "Timers".to_owned(), false),
                // `tasks` is of `Tasks`, which made it.
                ("spawn".to_owned(), "Tasks".to_owned(), false),
                // A nullable type is the type.
                ("arm".to_owned(), "Timers".to_owned(), false),
                // Behind a `!`, and inside parentheses.
                ("wake".to_owned(), "Tasks".to_owned(), false),
                ("wake".to_owned(), "Tasks".to_owned(), false),
                // Two members: the path is kept whole.
                ("list.first".to_owned(), "Tasks".to_owned(), false),
                // A parameter of a function's type and a `vararg` name no type.
                ("wake".to_owned(), "Task".to_owned(), false),
                // Inside the block another `tasks` is of `Timers`; outside it, the first is of `Tasks` again.
                ("Timers".to_owned(), "".to_owned(), true),
                ("arm".to_owned(), "Timers".to_owned(), false),
                ("wake".to_owned(), "Tasks".to_owned(), false),
                // A local made by any call hangs on what it called, which the table may leave alone.
                ("make".to_owned(), "".to_owned(), true),
                ("arm".to_owned(), "make".to_owned(), false),
                // What a call's type arguments name is no call.
                ("Box".to_owned(), "".to_owned(), true),
                ("Task".to_owned(), "".to_owned(), false),
                // A first value that is no call makes no type, and one that is
                // a call of a longer path makes none either: what `builder`
                // returns is not read.
                ("Tasks.Companion".to_owned(), "".to_owned(), false),
                ("Tasks.builder".to_owned(), "".to_owned(), true),
                // What a call takes is no callee: `Tasks` is a type's name, not a constructor called.
                ("make".to_owned(), "".to_owned(), true),
                ("Tasks".to_owned(), "".to_owned(), false),
                // A type written for a local wins over its first value.
                ("Timers".to_owned(), "".to_owned(), false),
                ("first".to_owned(), "List".to_owned(), false),
                ("arm".to_owned(), "Timers".to_owned(), false),
                // A local, a loop's variable, a destructuring's name and a `when`'s subject of no known type hide the parameter, and name nothing themselves.
                ("run".to_owned(), "".to_owned(), true),
                ("first".to_owned(), "List".to_owned(), false),
                ("run".to_owned(), "".to_owned(), true),
                ("first".to_owned(), "List".to_owned(), false),
                ("forEach".to_owned(), "List".to_owned(), false),
                // A destructuring in a lambda's parameters, and in a `for` loop.
                ("forEach".to_owned(), "List".to_owned(), false),
                // A member of a type written nested, and of one written from its package.
                ("build".to_owned(), "Request.Builder".to_owned(), false),
                ("arm".to_owned(), "net.queue.Timers".to_owned(), false),
                ("arm".to_owned(), "Timers".to_owned(), false),
                // A lambda's parameter written with a type, inside a call on a parameter; a bare use of it names nothing. The second lambda's `item` has no type, whatever the function's type wrote for its own.
                ("forEach".to_owned(), "List".to_owned(), false),
                ("Timers".to_owned(), "".to_owned(), false),
                ("arm".to_owned(), "Timers".to_owned(), false),
                ("forEach".to_owned(), "List".to_owned(), false),
                // Nor has the `it` a lambda names nothing for.
                ("forEach".to_owned(), "List".to_owned(), false),
                ("load".to_owned(), "".to_owned(), true),
                // The caught error, in its block alone: no use of its own.
                ("IOException".to_owned(), "".to_owned(), false),
                ("message".to_owned(), "IOException".to_owned(), false),
                ("log".to_owned(), "".to_owned(), true),
            ]
        );
        // Where the member is written, and where the type of what it hangs on is.
        let arm = facts
            .uses
            .iter()
            .find(|usage| usage.path[0].1 == [12, 11, 12, 14])
            .unwrap();
        assert_eq!(arm.path, [("arm".to_owned(), [12, 11, 12, 14])]);
        assert_eq!(
            arm.receiver.as_deref(),
            Some(&[("Timers".to_owned(), [5, 25, 5, 31])][..])
        );
    }

    #[test]
    fn a_val_or_var_parameter_of_a_primary_constructor_is_a_property_and_a_plain_one_a_name_of_the_class()
     {
        let facts = facts(
            "package p\n\nval task = 1\n\nopen class Base<T>(tasks: List<T>)\n\nclass Store(val table: Table, plain: Int, var size: Int = 0) : Base<Task>(listOf(1).map { task -> task }) {\n    val count = table.count()\n\n    fun each(table: (Int) -> Unit): Int = table.hashCode()\n\n    fun more(vararg table: Int): Int = table.size\n\n    init {\n        table.put(1, plain)\n    }\n}\n",
        );
        assert_eq!(
            declared(&facts),
            [
                ("task".to_owned(), Kind::Field),
                ("Base".to_owned(), Kind::Class),
                ("Base::<constructor>".to_owned(), Kind::Constructor),
                ("Store".to_owned(), Kind::Class),
                ("Store::<constructor>".to_owned(), Kind::Constructor),
                ("Store::table".to_owned(), Kind::Field),
                ("Store::size".to_owned(), Kind::Field),
                ("Store::count".to_owned(), Kind::Field),
                ("Store::each".to_owned(), Kind::Method),
                ("Store::more".to_owned(), Kind::Method)
            ]
        );
        // What hangs on a parameter inside the class is a member of its type;
        // a plain parameter is no use. A parameter of a function's type and a
        // `vararg` are names of no type: they hide the class parameter, and
        // what hangs on them names nothing, not `Table`'s members. A lambda's parameter is no use where
        // no scope around collects names, as in a supertype's constructor
        // call, whatever is declared under its name.
        assert_eq!(
            readings(&facts),
            [
                ("List".to_owned(), "".to_owned(), false),
                ("T".to_owned(), "".to_owned(), false),
                ("Table".to_owned(), "".to_owned(), false),
                // The supertype's constructor is called, and the type it names
                // as an argument is a type.
                ("Base".to_owned(), "".to_owned(), true),
                ("Task".to_owned(), "".to_owned(), false),
                ("listOf".to_owned(), "".to_owned(), true),
                ("count".to_owned(), "Table".to_owned(), false),
                ("put".to_owned(), "Table".to_owned(), false)
            ]
        );
    }

    #[test]
    fn the_body_of_a_getter_or_a_setter_is_a_scope_of_its_own() {
        let facts = facts(
            "package p\n\nclass Box {\n    var count: Int = 0\n        set(value) {\n            field = value\n        }\n\n    var other: Int = 0\n        set(limit) {\n            val copy = limit\n            count = copy\n        }\n\n    val doubled: Int\n        get() {\n            val copy = field\n            return copy\n        }\n}\n\nvar third: Int = 0\n    set {\n        field = value - 1\n    }\n",
        );
        assert_eq!(facts.errors, 0, "the file parses");
        // `count` is a property of the class. `value`, the parameter a setter
        // names, `field`, and what a block declares are no uses.
        assert_eq!(
            readings(&facts),
            [("count".to_owned(), "".to_owned(), false)]
        );
    }

    #[test]
    fn what_hangs_on_a_property_of_a_class_is_read_as_a_path_from_the_property() {
        let facts = facts(
            "package p\n\nopen class Base {\n    open fun flush() {}\n}\n\nclass Holder : Base() {\n    val table: Table = Table()\n\n    fun count(): Int = table.count()\n\n    fun each(callback: (table: Table) -> Unit): Int = table.hashCode()\n\n    override fun flush() {\n        super<Base>.flush()\n    }\n}\n",
        );
        assert_eq!(facts.errors, 0, "the file parses");
        // The type of a property is not read yet: `table.count()` is a path
        // from `table`, which the table resolves name by name. The parameter
        // of a function's type is no name of the scope: `table` in `each` is
        // the property's name, and nothing hangs on it as on `Table`. A base
        // that is not a name is no callee: the type that `super<Base>` names
        // is no constructor called.
        assert_eq!(
            readings(&facts),
            [
                ("Base".to_owned(), "".to_owned(), true),
                ("Table".to_owned(), "".to_owned(), false),
                ("Table".to_owned(), "".to_owned(), true),
                ("table.count".to_owned(), "".to_owned(), true),
                ("Table".to_owned(), "".to_owned(), false),
                ("Base".to_owned(), "".to_owned(), false)
            ]
        );
    }

    #[test]
    fn a_name_written_bare_inside_the_lambda_of_a_scope_function_is_read_with_a_mark() {
        let facts = facts(
            "package p\n\nclass Queue {\n    fun push(x: Int) {}\n}\n\nclass Holder(val queue: Queue) {\n    fun run(x: Int) {\n        queue.apply { push(1) }\n        with(x) { push(2) }\n        x.let { push(it) }\n        queue.also { push(it) }.run { push(1) }\n        queue.run { this.push(3) }\n        listOf(1).forEach { push(4) }\n        push(5)\n        queue.apply { Store(8) }\n        run { push(6) }\n        queue.apply({ push(7) })\n        with(queue, { push(8) })\n    }\n}\n",
        );
        assert_eq!(facts.errors, 0, "the file parses");
        // Bare calls can target the lambda receiver in apply, with and
        // qualified run. Explicit `this.push` there has no known target.
        let marked = |name: &str| {
            facts
                .uses
                .iter()
                .filter(|use_| use_.path[0].0 == name)
                .map(|use_| use_.inside_receiver)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            marked("push"),
            [
                true, true, false, false, true, false, false, false, true, true
            ]
        );
        assert_eq!(marked("Store"), [true]);
        assert_eq!(marked("queue"), [false]);
        assert_eq!(
            readings(&facts),
            [
                ("Queue".to_owned(), "".to_owned(), false),
                ("apply".to_owned(), "Queue".to_owned(), false),
                ("push".to_owned(), "".to_owned(), true),
                ("with".to_owned(), "".to_owned(), true),
                ("push".to_owned(), "".to_owned(), true),
                ("let".to_owned(), "Int".to_owned(), false),
                ("push".to_owned(), "".to_owned(), true),
                ("also".to_owned(), "Queue".to_owned(), false),
                ("push".to_owned(), "".to_owned(), true),
                ("push".to_owned(), "".to_owned(), true),
                ("run".to_owned(), "Queue".to_owned(), false),
                ("listOf".to_owned(), "".to_owned(), true),
                ("push".to_owned(), "".to_owned(), true),
                ("push".to_owned(), "".to_owned(), true),
                ("apply".to_owned(), "Queue".to_owned(), false),
                ("Store".to_owned(), "".to_owned(), true),
                ("run".to_owned(), "".to_owned(), true),
                ("push".to_owned(), "".to_owned(), true),
                ("apply".to_owned(), "Queue".to_owned(), false),
                ("push".to_owned(), "".to_owned(), true),
                ("with".to_owned(), "".to_owned(), true),
                ("queue".to_owned(), "".to_owned(), false),
                ("push".to_owned(), "".to_owned(), true)
            ]
        );
    }

    #[test]
    fn a_property_of_a_type_hides_a_constructor_parameter_of_the_same_spelling() {
        let facts = facts(
            "package p\n\nclass Holder(store: Store) {\n    fun before(): Int = store.count()\n\n    private val store: Child = store.child()\n\n    fun total(): Int = store.count()\n}\n",
        );
        assert_eq!(facts.errors, 0, "the file parses");
        // In its own first value the property's name is the constructor
        // parameter's. Neither method sees that constructor parameter.
        assert_eq!(
            readings(&facts),
            [
                ("Store".to_owned(), "".to_owned(), false),
                ("Child".to_owned(), "".to_owned(), false),
                ("child".to_owned(), "Store".to_owned(), false)
            ]
        );
    }

    #[test]
    fn a_nested_type_sees_no_typed_name_of_the_type_around_it() {
        let facts = facts(
            "package p\n\nclass Outer(val store: Store) {\n    inner class Inner {\n        fun total(): Int = store.count()\n    }\n}\n",
        );
        assert_eq!(facts.errors, 0, "the file parses");
        // `store` in `Inner` names no parameter of `Outer`: it is a path from
        // a name, and no member of `Store` is written.
        assert_eq!(
            readings(&facts),
            [
                ("Store".to_owned(), "".to_owned(), false),
                ("store.count".to_owned(), "".to_owned(), true)
            ]
        );
    }

    #[test]
    fn a_constructor_initializer_types_one_local_and_only_if_the_callee_is_not_a_local() {
        let facts = facts(
            "fun check(Parts: () -> Pair<Int, Int>) {\n    val local = Parts()\n    local.count()\n    val (first, second) = Pair(1, 2)\n    first.count()\n    second.count()\n    val f: () -> Unit = Callable()\n    f.invoke()\n    val whole = Pair(1, 2)\n    whole.count()\n}\n",
        );
        assert_eq!(facts.errors, 0);
        let receivers: Vec<_> = facts
            .uses
            .iter()
            .filter(|use_| use_.path[0].0 == "count")
            .map(|use_| use_.receiver.as_ref().map(|path| path[0].0.as_str()))
            .collect();
        assert_eq!(receivers, [Some("Pair")]);
        assert!(!facts.uses.iter().any(|u| u.path[0].0 == "invoke"));
    }

    #[test]
    fn a_lambda_s_it_is_of_no_type_however_a_name_of_that_spelling_is_typed_around() {
        let facts = facts(
            "package p\n\nfun run(it: Timers, others: List<Tasks>): Int {\n    others.forEach { it.arm(1, 2L) }\n    return 0\n}\n",
        );
        assert_eq!(facts.errors, 0, "the file parses");
        assert_eq!(
            readings(&facts),
            [
                ("Timers".to_owned(), "".to_owned(), false),
                ("List".to_owned(), "".to_owned(), false),
                ("Tasks".to_owned(), "".to_owned(), false),
                ("forEach".to_owned(), "List".to_owned(), false)
            ]
        );
    }

    #[test]
    fn explicit_lambda_parameters_leave_an_outer_it_visible() {
        let facts = facts(
            "val it = 1\nfun top(values: List<Int>) = values.map { value -> it }\nfun nested(it: Clock, values: List<Int>) = values.map { value -> it.arm() }\n",
        );
        assert_eq!(facts.errors, 0);
        assert_eq!(facts.uses.iter().filter(|u| u.path[0].0 == "it").count(), 1);
        let receiver = facts
            .uses
            .iter()
            .find(|u| u.path[0].0 == "arm")
            .and_then(|u| u.receiver.as_ref())
            .and_then(|path| path.first());
        assert_eq!(receiver.map(|(name, _)| name.as_str()), Some("Clock"));
    }

    #[test]
    fn an_object_and_a_companion_do_not_inherit_outer_parameter_types() {
        let facts = facts(
            "class Outer(val store: Store) {\n    object Inner {\n        val store: Child = Child()\n        fun inner() = store.count()\n    }\n    companion object {\n        val store: Child = Child()\n        fun companionCount() = store.count()\n    }\n    fun outer() = store.count()\n}\n",
        );
        assert_eq!(facts.errors, 0);
        let calls: Vec<_> = facts
            .uses
            .iter()
            .filter(|u| u.path.last().is_some_and(|(name, _)| name == "count"))
            .map(|u| u.receiver.as_ref().map(|r| r[0].0.as_str()))
            .collect();
        assert_eq!(calls, [None, None, Some("Store")]);
    }

    fn parts(dotted: &str) -> Vec<String> {
        dotted.split('.').map(str::to_owned).collect()
    }
}
