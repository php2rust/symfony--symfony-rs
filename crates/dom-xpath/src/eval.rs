//! The evaluation of an expression over a [`Tree`]: axes, node tests,
//! predicates, operators and XPath 1.0's core function library, as
//! libxml 2.9.14 evaluates them for `DOMXPath::evaluate()`.
//!
//! Upstream: none

use std::cell::OnceCell;
use std::collections::HashMap;

use crate::ast::{Axis, BinaryOp, Expr, NodeTest, Start, Step};
use crate::error::XPathError;
use crate::number;
use crate::tree::{NodeId, NodeType, Tree, XNode};
use crate::value::Value;

/// The namespace bound to the `xml` prefix.
const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// The evaluation context: the node, its position and the size.
#[derive(Debug, Clone, Copy)]
struct Context {
    node: XNode,
    position: usize,
    size: usize,
}

/// Evaluates expressions over one tree.
pub struct Evaluator<'t, T: Tree + ?Sized> {
    tree: &'t T,
    namespaces: &'t HashMap<String, String>,
    /// The document order, made when a node set must be sorted.
    order: OnceCell<HashMap<NodeId, usize>>,
}

impl<'t, T: Tree + ?Sized> Evaluator<'t, T> {
    /// An evaluator; `namespaces` maps the registered prefixes.
    pub const fn new(tree: &'t T, namespaces: &'t HashMap<String, String>) -> Self {
        Self {
            tree,
            namespaces,
            order: OnceCell::new(),
        }
    }

    fn document_order(&self) -> HashMap<NodeId, usize> {
        let mut order = HashMap::new();
        let mut stack = vec![self.tree.root()];
        while let Some(n) = stack.pop() {
            order.insert(n, order.len());
            stack.extend(self.tree.children(n).iter().rev());
        }
        order
    }

    /// The value of `expr` with `node` as the context node.
    pub fn evaluate(&self, expr: &Expr, node: XNode) -> Result<Value, XPathError> {
        // outside a predicate, libxml has no context position or size
        self.eval(
            expr,
            Context {
                node,
                position: 0,
                size: 0,
            },
        )
    }

    fn key(&self, node: XNode) -> (usize, usize, usize) {
        let order = self.order.get_or_init(|| self.document_order());
        let pre = |n: NodeId| order.get(&n).copied().unwrap_or(usize::MAX);
        match node {
            XNode::Node(n) => (pre(n), 0, 0),
            XNode::Namespace(n, i) => (pre(n), 1, i),
            XNode::Attribute(n, i) => (pre(n), 2, i),
        }
    }

    /// Sorts in document order and removes duplicates.
    fn sort(&self, nodes: &mut Vec<XNode>) {
        if nodes.len() < 2 {
            return;
        }
        nodes.sort_by_key(|n| self.key(*n));
        nodes.dedup();
    }

    fn eval(&self, expr: &Expr, ctx: Context) -> Result<Value, XPathError> {
        Ok(match expr {
            Expr::Literal(s) => Value::String(s.clone()),
            Expr::Number(n) => Value::Number(*n),
            Expr::Variable(_) => return Err(XPathError::UndefinedVariable),
            Expr::Negate(e) => Value::Number(-self.number(&self.eval(e, ctx)?)),
            Expr::Call(name, args) => self.call(name, args, ctx)?,
            Expr::Filter(primary, predicates) => {
                let Value::NodeSet(mut nodes) = self.eval(primary, ctx)? else {
                    return Err(XPathError::InvalidType);
                };
                for predicate in predicates {
                    nodes = self.filter(nodes, predicate)?;
                }
                Value::NodeSet(nodes)
            }
            Expr::Path { start, steps } => {
                let mut nodes = match start {
                    Start::Root => vec![XNode::Node(self.tree.root())],
                    Start::Context => vec![ctx.node],
                    Start::Filter(e) => match self.eval(e, ctx)? {
                        Value::NodeSet(n) => n,
                        _ => return Err(XPathError::InvalidType),
                    },
                };
                for step in steps {
                    nodes = self.step(&nodes, step)?;
                }
                Value::NodeSet(nodes)
            }
            Expr::Binary(op, left, right) => match op {
                BinaryOp::Or => Value::Boolean(
                    Self::boolean(&self.eval(left, ctx)?) || Self::boolean(&self.eval(right, ctx)?),
                ),
                BinaryOp::And => Value::Boolean(
                    Self::boolean(&self.eval(left, ctx)?) && Self::boolean(&self.eval(right, ctx)?),
                ),
                BinaryOp::Union => {
                    let (Value::NodeSet(mut a), Value::NodeSet(b)) =
                        (self.eval(left, ctx)?, self.eval(right, ctx)?)
                    else {
                        return Err(XPathError::InvalidType);
                    };
                    a.extend(b);
                    self.sort(&mut a);
                    Value::NodeSet(a)
                }
                BinaryOp::Equal
                | BinaryOp::NotEqual
                | BinaryOp::Less
                | BinaryOp::LessEqual
                | BinaryOp::Greater
                | BinaryOp::GreaterEqual => {
                    let a = self.eval(left, ctx)?;
                    let b = self.eval(right, ctx)?;
                    Value::Boolean(self.compare(*op, &a, &b))
                }
                BinaryOp::Plus
                | BinaryOp::Minus
                | BinaryOp::Multiply
                | BinaryOp::Div
                | BinaryOp::Mod => {
                    let a = self.number(&self.eval(left, ctx)?);
                    let b = self.number(&self.eval(right, ctx)?);
                    Value::Number(match op {
                        BinaryOp::Plus => a + b,
                        BinaryOp::Minus => a - b,
                        BinaryOp::Multiply => a * b,
                        BinaryOp::Div => a / b,
                        _ => a % b,
                    })
                }
            },
        })
    }

    /// The nodes of `nodes` for which `predicate` holds, positions in
    /// document order.
    fn filter(&self, nodes: Vec<XNode>, predicate: &Expr) -> Result<Vec<XNode>, XPathError> {
        let size = nodes.len();
        let mut kept = Vec::new();
        for (i, node) in nodes.into_iter().enumerate() {
            let ctx = Context {
                node,
                position: i + 1,
                size,
            };
            if self.predicate_holds(predicate, ctx)? {
                kept.push(node);
            }
        }
        Ok(kept)
    }

    fn predicate_holds(&self, predicate: &Expr, ctx: Context) -> Result<bool, XPathError> {
        Ok(match self.eval(predicate, ctx)? {
            #[expect(clippy::cast_precision_loss, reason = "positions are small")]
            #[expect(clippy::float_cmp, reason = "XPath compares a position exactly")]
            Value::Number(n) => n == ctx.position as f64,
            other => Self::boolean(&other),
        })
    }

    fn step(&self, nodes: &[XNode], step: &Step) -> Result<Vec<XNode>, XPathError> {
        if let NodeTest::Name { prefix, .. } = &step.test {
            // libxml looks for the namespace before it takes a node
            self.resolve(prefix.as_ref())?;
        }
        let mut out = Vec::new();
        for node in nodes {
            let mut selected: Vec<XNode> = Vec::new();
            for candidate in self.axis(*node, step.axis) {
                if self.test(candidate, step.axis, &step.test)? {
                    selected.push(candidate);
                }
            }
            // `selected` is in axis order: reverse for a reverse axis
            for predicate in &step.predicates {
                selected = self.filter(selected, predicate)?;
            }
            out.extend(selected);
        }
        // these axes of one node are in document order
        let sorted = nodes.len() == 1
            && matches!(
                step.axis,
                Axis::SelfAxis
                    | Axis::Child
                    | Axis::Descendant
                    | Axis::DescendantOrSelf
                    | Axis::FollowingSibling
                    | Axis::Attribute
            );
        if !sorted {
            self.sort(&mut out);
        }
        Ok(out)
    }

    fn is_xpath_child(&self, n: NodeId) -> bool {
        !matches!(
            self.tree.node_type(n),
            NodeType::DocumentType | NodeType::Document
        )
    }

    fn children(&self, n: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.tree
            .children(n)
            .iter()
            .copied()
            .filter(|c| self.is_xpath_child(*c))
    }

    fn descendants(&self, n: NodeId, out: &mut Vec<XNode>) {
        for c in self.children(n) {
            out.push(XNode::Node(c));
            self.descendants(c, out);
        }
    }

    fn parent(&self, node: XNode) -> Option<NodeId> {
        match node {
            XNode::Node(n) => self.tree.parent(n),
            XNode::Attribute(n, _) | XNode::Namespace(n, _) => Some(n),
        }
    }

    fn siblings(&self, n: NodeId) -> (Vec<NodeId>, Vec<NodeId>) {
        let Some(parent) = self.tree.parent(n) else {
            return (Vec::new(), Vec::new());
        };
        let all: Vec<NodeId> = self.children(parent).collect();
        let at = all.iter().position(|c| *c == n).unwrap_or(all.len());
        let before = all.get(..at).unwrap_or_default().to_vec();
        let after = all.get(at + 1..).unwrap_or_default().to_vec();
        (before, after)
    }

    /// The nodes of an axis, in axis order.
    fn axis(&self, node: XNode, axis: Axis) -> Vec<XNode> {
        let mut out = Vec::new();
        match axis {
            Axis::SelfAxis => out.push(node),
            Axis::Child => {
                if let XNode::Node(n) = node {
                    out.extend(self.children(n).map(XNode::Node));
                }
            }
            Axis::Descendant | Axis::DescendantOrSelf => {
                if axis == Axis::DescendantOrSelf {
                    out.push(node);
                }
                if let XNode::Node(n) = node {
                    self.descendants(n, &mut out);
                }
            }
            Axis::Parent => out.extend(self.parent(node).map(XNode::Node)),
            Axis::Ancestor | Axis::AncestorOrSelf => {
                if axis == Axis::AncestorOrSelf {
                    out.push(node);
                }
                let mut at = self.parent(node);
                while let Some(p) = at {
                    out.push(XNode::Node(p));
                    at = self.tree.parent(p);
                }
            }
            Axis::FollowingSibling => {
                if let XNode::Node(n) = node {
                    out.extend(self.siblings(n).1.into_iter().map(XNode::Node));
                }
            }
            Axis::PrecedingSibling => {
                if let XNode::Node(n) = node {
                    out.extend(self.siblings(n).0.into_iter().rev().map(XNode::Node));
                }
            }
            Axis::Following => {
                // libxml starts an attribute's or namespace's following
                // axis after its element's subtree, as an element's
                let mut at = Some(node.owner());
                while let Some(n) = at {
                    for s in self.siblings(n).1 {
                        out.push(XNode::Node(s));
                        self.descendants(s, &mut out);
                    }
                    at = self.tree.parent(n);
                }
            }
            Axis::Preceding => {
                let start = node.owner();
                let mut at = Some(start);
                while let Some(n) = at {
                    for s in self.siblings(n).0.into_iter().rev() {
                        let mut subtree = vec![XNode::Node(s)];
                        self.descendants(s, &mut subtree);
                        out.extend(subtree.into_iter().rev());
                    }
                    at = self.tree.parent(n);
                }
            }
            Axis::Attribute => {
                if let XNode::Node(n) = node
                    && self.tree.node_type(n) == NodeType::Element
                {
                    let count = self.tree.attributes(n).len();
                    out.extend((0..count).map(|i| XNode::Attribute(n, i)));
                }
            }
            Axis::Namespace => {
                if let XNode::Node(n) = node
                    && self.tree.node_type(n) == NodeType::Element
                {
                    let count = self.tree.namespaces(n).len();
                    out.extend((0..count).map(|i| XNode::Namespace(n, i)));
                }
            }
        }
        out
    }

    fn resolve(&self, prefix: Option<&String>) -> Result<Option<String>, XPathError> {
        match prefix {
            None => Ok(None),
            Some(p) if p == "xml" => Ok(Some(XML_NAMESPACE.to_owned())),
            Some(p) => self
                .namespaces
                .get(p)
                .cloned()
                .map(Some)
                .ok_or(XPathError::UndefinedNamespacePrefix),
        }
    }

    fn test(&self, node: XNode, axis: Axis, test: &NodeTest) -> Result<bool, XPathError> {
        Ok(match test {
            NodeTest::Node => true,
            NodeTest::Text => matches!(node, XNode::Node(n)
                if matches!(self.tree.node_type(n), NodeType::Text | NodeType::Cdata)),
            NodeTest::Comment => {
                matches!(node, XNode::Node(n) if self.tree.node_type(n) == NodeType::Comment)
            }
            NodeTest::ProcessingInstruction(target) => match node {
                XNode::Node(n) if self.tree.node_type(n) == NodeType::ProcessingInstruction => {
                    target.as_ref().is_none_or(|t| *t == self.tree.pi_target(n))
                }
                _ => false,
            },
            NodeTest::Name { prefix, local } => {
                let namespace = self.resolve(prefix.as_ref())?;
                match (axis, node) {
                    (Axis::Attribute, XNode::Attribute(n, i)) => {
                        let attributes = self.tree.attributes(n);
                        let Some(attribute) = attributes.get(i) else {
                            return Ok(false);
                        };
                        local.as_ref().is_none_or(|l| *l == attribute.name.local)
                            && (prefix.is_none() && local.is_none()
                                || attribute.name.namespace == namespace)
                    }
                    (Axis::Namespace, XNode::Namespace(n, i)) => {
                        prefix.is_none()
                            && local.as_ref().is_none_or(|l| {
                                self.tree.namespaces(n).get(i).is_some_and(|(p, _)| p == l)
                            })
                    }
                    (_, XNode::Node(n)) => match self.tree.element_name(n) {
                        Some(name) => {
                            local.as_ref().is_none_or(|l| *l == name.local)
                                && (prefix.is_none() && local.is_none()
                                    || name.namespace == namespace)
                        }
                        None => false,
                    },
                    _ => false,
                }
            }
        })
    }

    /// The string-value of a node.
    pub fn string_value(&self, node: XNode) -> String {
        match node {
            XNode::Attribute(n, i) => self
                .tree
                .attributes(n)
                .get(i)
                .map_or_else(Default::default, |a| a.value.clone()),
            XNode::Namespace(n, i) => self
                .tree
                .namespaces(n)
                .get(i)
                .map_or_else(Default::default, |(_, uri)| uri.clone()),
            XNode::Node(n) => match self.tree.node_type(n) {
                NodeType::Document | NodeType::Element => {
                    let mut out = String::new();
                    self.text_of(n, &mut out);
                    out
                }
                NodeType::DocumentType => String::new(),
                _ => self.tree.character_data(n),
            },
        }
    }

    fn text_of(&self, n: NodeId, out: &mut String) {
        for c in self.tree.children(n) {
            match self.tree.node_type(*c) {
                NodeType::Text | NodeType::Cdata => out.push_str(&self.tree.character_data(*c)),
                NodeType::Element => self.text_of(*c, out),
                _ => {}
            }
        }
    }

    /// `string($value)`.
    pub fn string(&self, value: &Value) -> String {
        match value {
            Value::NodeSet(nodes) => nodes
                .first()
                .map_or_else(Default::default, |n| self.string_value(*n)),
            Value::Boolean(b) => if *b { "true" } else { "false" }.to_owned(),
            Value::Number(n) => number::to_string(*n),
            Value::String(s) => s.clone(),
        }
    }

    /// `number($value)`.
    pub fn number(&self, value: &Value) -> f64 {
        match value {
            Value::Number(n) => *n,
            Value::Boolean(b) => f64::from(u8::from(*b)),
            Value::String(s) => number::from_string(s),
            Value::NodeSet(_) => number::from_string(&self.string(value)),
        }
    }

    /// `boolean($value)`.
    pub fn boolean(value: &Value) -> bool {
        match value {
            Value::NodeSet(n) => !n.is_empty(),
            Value::Boolean(b) => *b,
            Value::Number(n) => *n != 0.0 && !n.is_nan(),
            Value::String(s) => !s.is_empty(),
        }
    }

    fn compare(&self, op: BinaryOp, a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::NodeSet(x), Value::NodeSet(y)) => x.iter().any(|m| {
                let sm = self.string_value(*m);
                y.iter().any(|n| {
                    let sn = self.string_value(*n);
                    self.compare_atoms(op, &Value::String(sm.clone()), &Value::String(sn))
                })
            }),
            (Value::NodeSet(x), other) => self.compare_set(op, x, other, false),
            (other, Value::NodeSet(y)) => self.compare_set(op, y, other, true),
            _ => self.compare_atoms(op, a, b),
        }
    }

    fn compare_set(&self, op: BinaryOp, set: &[XNode], other: &Value, swapped: bool) -> bool {
        let pair = |v: Value| {
            if swapped {
                self.compare_atoms(op, other, &v)
            } else {
                self.compare_atoms(op, &v, other)
            }
        };
        match other {
            Value::Boolean(_) => pair(Value::Boolean(!set.is_empty())),
            Value::Number(_) => set
                .iter()
                .any(|n| pair(Value::Number(number::from_string(&self.string_value(*n))))),
            _ => set
                .iter()
                .any(|n| pair(Value::String(self.string_value(*n)))),
        }
    }

    fn compare_atoms(&self, op: BinaryOp, a: &Value, b: &Value) -> bool {
        match op {
            BinaryOp::Equal | BinaryOp::NotEqual => {
                let equal = if matches!(a, Value::Boolean(_)) || matches!(b, Value::Boolean(_)) {
                    Self::boolean(a) == Self::boolean(b)
                } else if matches!(a, Value::Number(_)) || matches!(b, Value::Number(_)) {
                    #[expect(
                        clippy::float_cmp,
                        reason = "XPath's `=` on numbers is IEEE 754 equality"
                    )]
                    let equal = self.number(a) == self.number(b);
                    equal
                } else {
                    self.string(a) == self.string(b)
                };
                equal == (op == BinaryOp::Equal)
            }
            _ => {
                let (x, y) = (self.number(a), self.number(b));
                match op {
                    BinaryOp::Less => x < y,
                    BinaryOp::LessEqual => x <= y,
                    BinaryOp::Greater => x > y,
                    _ => x >= y,
                }
            }
        }
    }

    fn node_set(&self, arg: &Expr, ctx: Context) -> Result<Vec<XNode>, XPathError> {
        match self.eval(arg, ctx)? {
            Value::NodeSet(n) => Ok(n),
            _ => Err(XPathError::InvalidType),
        }
    }

    /// The first node of the argument, or the context node.
    fn subject(&self, args: &[Expr], ctx: Context) -> Result<Option<XNode>, XPathError> {
        Ok(match args.first() {
            Some(arg) => self.node_set(arg, ctx)?.first().copied(),
            None => Some(ctx.node),
        })
    }

    fn string_arg(&self, args: &[Expr], i: usize, ctx: Context) -> Result<String, XPathError> {
        match args.get(i) {
            Some(arg) => Ok(self.string(&self.eval(arg, ctx)?)),
            None => Ok(self.string_value(ctx.node)),
        }
    }

    fn number_arg(&self, args: &[Expr], i: usize, ctx: Context) -> Result<f64, XPathError> {
        match args.get(i) {
            Some(arg) => Ok(self.number(&self.eval(arg, ctx)?)),
            None => Ok(number::from_string(&self.string_value(ctx.node))),
        }
    }

    fn name_parts(&self, node: XNode) -> (String, String, String) {
        match node {
            XNode::Node(n) => match self.tree.node_type(n) {
                NodeType::Element => self
                    .tree
                    .element_name(n)
                    .map_or_else(Default::default, |q| {
                        (
                            q.qualified(),
                            q.local.clone(),
                            q.namespace.unwrap_or_default(),
                        )
                    }),
                NodeType::ProcessingInstruction => {
                    let target = self.tree.pi_target(n);
                    (target.clone(), target, String::new())
                }
                _ => Default::default(),
            },
            XNode::Attribute(n, i) => {
                self.tree
                    .attributes(n)
                    .get(i)
                    .map_or_else(Default::default, |a| {
                        (
                            a.name.qualified(),
                            a.name.local.clone(),
                            a.name.namespace.clone().unwrap_or_default(),
                        )
                    })
            }
            XNode::Namespace(n, i) => self
                .tree
                .namespaces(n)
                .get(i)
                .map_or_else(Default::default, |(p, _)| {
                    (p.clone(), p.clone(), String::new())
                }),
        }
    }

    #[expect(clippy::too_many_lines, reason = "one match over the core functions")]
    fn call(&self, name: &str, args: &[Expr], ctx: Context) -> Result<Value, XPathError> {
        let arity = |min: usize, max: usize| {
            if args.len() < min || args.len() > max {
                Err(XPathError::InvalidArity)
            } else {
                Ok(())
            }
        };
        #[expect(clippy::cast_precision_loss, reason = "positions and counts are small")]
        Ok(match name {
            "last" => {
                arity(0, 0)?;
                if ctx.size == 0 {
                    return Err(XPathError::InvalidContextSize);
                }
                Value::Number(ctx.size as f64)
            }
            "position" => {
                arity(0, 0)?;
                if ctx.position == 0 {
                    return Err(XPathError::InvalidContextPosition);
                }
                Value::Number(ctx.position as f64)
            }
            "count" => {
                arity(1, 1)?;
                Value::Number(self.node_set(first(args)?, ctx)?.len() as f64)
            }
            "id" => {
                arity(1, 1)?;
                let ids: Vec<String> = match self.eval(first(args)?, ctx)? {
                    Value::NodeSet(nodes) => nodes
                        .iter()
                        .flat_map(|n| split_ids(&self.string_value(*n)))
                        .collect(),
                    other => split_ids(&self.string(&other)),
                };
                let mut found = Vec::new();
                let mut all = Vec::new();
                self.descendants(self.tree.root(), &mut all);
                for node in all {
                    if let XNode::Node(n) = node
                        && self.tree.node_type(n) == NodeType::Element
                        && self
                            .tree
                            .attributes(n)
                            .iter()
                            .any(|a| self.tree.is_id(n, a) && ids.contains(&a.value))
                    {
                        found.push(node);
                    }
                }
                Value::NodeSet(found)
            }
            "local-name" | "name" | "namespace-uri" => {
                arity(0, 1)?;
                let parts = self
                    .subject(args, ctx)?
                    .map_or_else(Default::default, |n| self.name_parts(n));
                Value::String(match name {
                    "name" => parts.0,
                    "local-name" => parts.1,
                    _ => parts.2,
                })
            }
            "string" => {
                arity(0, 1)?;
                Value::String(self.string_arg(args, 0, ctx)?)
            }
            "concat" => {
                arity(2, usize::MAX)?;
                let mut out = String::new();
                for i in 0..args.len() {
                    out.push_str(&self.string_arg(args, i, ctx)?);
                }
                Value::String(out)
            }
            "starts-with" | "contains" | "substring-before" | "substring-after" => {
                arity(2, 2)?;
                let a = self.string_arg(args, 0, ctx)?;
                let b = self.string_arg(args, 1, ctx)?;
                match name {
                    "starts-with" => Value::Boolean(a.starts_with(&b)),
                    "contains" => Value::Boolean(a.contains(&b)),
                    "substring-before" => {
                        Value::String(a.find(&b).map_or_else(Default::default, |i| {
                            a.get(..i).unwrap_or_default().to_owned()
                        }))
                    }
                    _ => Value::String(a.find(&b).map_or_else(Default::default, |i| {
                        a.get(i + b.len()..).unwrap_or_default().to_owned()
                    })),
                }
            }
            "substring" => {
                arity(2, 3)?;
                let s = self.string_arg(args, 0, ctx)?;
                let start = round(self.number_arg(args, 1, ctx)?);
                let end = if args.len() == 3 {
                    start + round(self.number_arg(args, 2, ctx)?)
                } else {
                    f64::INFINITY
                };
                Value::String(
                    s.chars()
                        .enumerate()
                        .filter(|(i, _)| {
                            let p = (*i + 1) as f64;
                            p >= start && p < end
                        })
                        .map(|(_, c)| c)
                        .collect(),
                )
            }
            "string-length" => {
                arity(0, 1)?;
                Value::Number(self.string_arg(args, 0, ctx)?.chars().count() as f64)
            }
            "normalize-space" => {
                arity(0, 1)?;
                let s = self.string_arg(args, 0, ctx)?;
                Value::String(
                    s.split([' ', '\t', '\n', '\r'])
                        .filter(|w| !w.is_empty())
                        .collect::<Vec<_>>()
                        .join(" "),
                )
            }
            "translate" => {
                arity(3, 3)?;
                let s = self.string_arg(args, 0, ctx)?;
                let from: Vec<char> = self.string_arg(args, 1, ctx)?.chars().collect();
                let to: Vec<char> = self.string_arg(args, 2, ctx)?.chars().collect();
                Value::String(
                    s.chars()
                        .filter_map(|c| match from.iter().position(|f| *f == c) {
                            Some(i) => to.get(i).copied(),
                            None => Some(c),
                        })
                        .collect(),
                )
            }
            "boolean" => {
                arity(1, 1)?;
                Value::Boolean(Self::boolean(&self.eval(first(args)?, ctx)?))
            }
            "not" => {
                arity(1, 1)?;
                Value::Boolean(!Self::boolean(&self.eval(first(args)?, ctx)?))
            }
            "true" | "false" => {
                arity(0, 0)?;
                Value::Boolean(name == "true")
            }
            "lang" => {
                arity(1, 1)?;
                let wanted = self.string_arg(args, 0, ctx)?.to_ascii_lowercase();
                let mut at = Some(ctx.node.owner());
                let mut lang = None;
                while let Some(n) = at {
                    if let Some(a) = self.tree.attributes(n).into_iter().find(|a| {
                        a.name.local == "lang" && a.name.namespace.as_deref() == Some(XML_NAMESPACE)
                    }) {
                        lang = Some(a.value.to_ascii_lowercase());
                        break;
                    }
                    at = self.tree.parent(n);
                }
                Value::Boolean(lang.is_some_and(|l| {
                    l.strip_prefix(&wanted)
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
                }))
            }
            "number" => {
                arity(0, 1)?;
                Value::Number(self.number_arg(args, 0, ctx)?)
            }
            "sum" => {
                arity(1, 1)?;
                Value::Number(
                    self.node_set(first(args)?, ctx)?
                        .iter()
                        .map(|n| number::from_string(&self.string_value(*n)))
                        .fold(0.0, |sum, n| sum + n),
                )
            }
            "floor" | "ceiling" | "round" => {
                arity(1, 1)?;
                let n = self.number(&self.eval(first(args)?, ctx)?);
                Value::Number(match name {
                    "floor" => n.floor(),
                    "ceiling" => n.ceil(),
                    _ => round(n),
                })
            }
            _ => return Err(XPathError::UnregisteredFunction(name.to_owned())),
        })
    }
}

fn split_ids(s: &str) -> Vec<String> {
    s.split([' ', '\t', '\n', '\r'])
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `round()`: half up, with -0 for -0.5 to -0.
fn round(n: f64) -> f64 {
    if n.is_nan() || n.is_infinite() {
        return n;
    }
    if (-0.5..0.0).contains(&n) {
        return -0.0;
    }
    (n + 0.5).floor()
}

fn first(args: &[Expr]) -> Result<&Expr, XPathError> {
    args.first().ok_or(XPathError::InvalidArity)
}
