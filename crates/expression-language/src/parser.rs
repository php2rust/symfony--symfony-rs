//! Port of Symfony\Component\ExpressionLanguage\Parser.php: a precedence
//! climbing parser from a token stream to a node tree.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/expression-language Parser.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::expression_function::Functions;
use crate::lexer::match_name;
use crate::node::{
    ArrayNode, BinaryNode, ConditionalNode, ConstantNode, FunctionNode, GetAttrNode, GetAttrType,
    NameNode, Node, NullCoalesceNode, NullCoalescedNameNode, UnaryNode,
};
use crate::syntax_error::Error;
use crate::token::TokenType;
use crate::token_stream::TokenStream;

/// `Parser::IGNORE_UNKNOWN_VARIABLES`.
pub const IGNORE_UNKNOWN_VARIABLES: u32 = 1;
/// `Parser::IGNORE_UNKNOWN_FUNCTIONS`.
pub const IGNORE_UNKNOWN_FUNCTIONS: u32 = 2;

const MAX_NESTING_LEVEL: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Associativity {
    Left,
    Right,
}

fn unary_precedence(operator: &[u8]) -> Option<i32> {
    Some(match operator {
        b"not" | b"!" => 50,
        b"-" | b"+" | b"~" => 500,
        _ => return None,
    })
}

fn binary_operator(operator: &[u8]) -> Option<(i32, Associativity)> {
    use Associativity::{Left, Right};
    Some(match operator {
        b"or" | b"||" => (10, Left),
        b"xor" => (12, Left),
        b"and" | b"&&" => (15, Left),
        b"|" => (16, Left),
        b"^" => (17, Left),
        b"&" => (18, Left),
        b"==" | b"===" | b"!=" | b"!==" | b"<" | b">" | b">=" | b"<=" | b"not in" | b"in"
        | b"contains" | b"starts with" | b"ends with" | b"matches" => (20, Left),
        b".." | b"<<" | b">>" => (25, Left),
        b"+" | b"-" => (30, Left),
        b"~" => (40, Left),
        b"*" | b"/" | b"%" => (60, Left),
        b"**" => (200, Right),
        _ => return None,
    })
}

/// The variables that an expression reads, in reading order, with the
/// position of the first read without `??` (`None` when `??` guards every
/// read).
pub type Variables = Vec<(PhpString, Option<usize>)>;

/// Parses token streams.
#[derive(Debug, Clone, Default)]
pub struct Parser {
    functions: Functions,
}

impl Parser {
    /// `new Parser($functions)`.
    pub fn new(functions: Functions) -> Self {
        Self { functions }
    }

    /// `parse($stream, $names, $flags)`. The names are the values of
    /// `names`; a string key is the name the compiled code uses
    /// (`['this' => 'container']`).
    pub fn parse(&self, stream: TokenStream, names: &PhpArray, flags: u32) -> Result<Node, Error> {
        self.do_parse(stream, names, flags).map(|(node, _)| node)
    }

    /// `parse($stream, $names, $flags)`, then `getVariables()`: the
    /// variables that the expression reads, in reading order. Each has the
    /// position where the expression first reads it without `??`, or
    /// `None` when `??` guards every read.
    pub fn parse_with_variables(
        &self,
        stream: TokenStream,
        names: &PhpArray,
        flags: u32,
    ) -> Result<(Node, Variables), Error> {
        self.do_parse(stream, names, flags)
    }

    /// `lint($stream, $names, $flags)`.
    pub fn lint(&self, stream: TokenStream, names: &PhpArray, flags: u32) -> Result<(), Error> {
        self.do_parse(stream, names, flags).map(|_| ())
    }

    fn do_parse(
        &self,
        stream: TokenStream,
        names: &PhpArray,
        flags: u32,
    ) -> Result<(Node, Variables), Error> {
        let mut state = State {
            functions: &self.functions,
            stream,
            names,
            flags,
            nesting_level: 0,
            variables: Vec::new(),
        };
        let (node, _) = state.parse_expression(0)?;
        if !state.stream.is_eof() {
            let current = state.stream.current();
            return Err(unexpected_token(
                current.kind,
                &current.value_string(),
                current.cursor(),
                state.stream.expression(),
            ));
        }
        Ok((node, state.variables))
    }
}

fn unexpected_token(
    kind: TokenType,
    value: &PhpString,
    cursor: usize,
    expression: &PhpString,
) -> Error {
    let mut message = format!("Unexpected token \"{}\" of value \"", kind.as_str()).into_bytes();
    message.extend_from_slice(value.as_bytes());
    message.extend_from_slice(b"\".");
    Error::syntax(message, cursor, expression.as_bytes())
}

/// A node and the depth of its tree.
type Deep = (Node, usize);

struct State<'a> {
    functions: &'a Functions,
    stream: TokenStream,
    names: &'a PhpArray,
    flags: u32,
    nesting_level: usize,
    variables: Variables,
}

impl State<'_> {
    fn expression(&self) -> &[u8] {
        self.stream.expression().as_bytes()
    }

    fn nested_too_deeply(&self) -> Error {
        Error::syntax(
            format!(
                "Expression is nested too deeply, the maximum nesting level is {MAX_NESTING_LEVEL}"
            ),
            self.stream.current().cursor(),
            self.expression(),
        )
    }

    /// `enterNestingLevel()`.
    fn enter_nesting_level(&mut self) -> Result<(), Error> {
        self.nesting_level += 1;
        if MAX_NESTING_LEVEL < self.nesting_level {
            return Err(self.nested_too_deeply());
        }
        Ok(())
    }

    /// `checkDepth($node)`: bounds the depth of the node tree while it is
    /// built. `below` is the depth of the deepest child of `node`.
    ///
    /// Upstream keeps the depths of the nodes in a map; here the functions
    /// return them with the nodes.
    fn check_depth(&self, node: Node, below: usize) -> Result<Deep, Error> {
        let depth = below + 1;
        if MAX_NESTING_LEVEL < depth {
            return Err(self.nested_too_deeply());
        }
        Ok((node, depth))
    }

    fn parse_expression(&mut self, precedence: i32) -> Result<Deep, Error> {
        let nesting_level = self.nesting_level;
        let result = self.parse_expression_inner(precedence, nesting_level);
        self.nesting_level = nesting_level;
        result
    }

    fn parse_expression_inner(
        &mut self,
        precedence: i32,
        nesting_level: usize,
    ) -> Result<Deep, Error> {
        self.enter_nesting_level()?;
        let (mut expr, mut depth) = self.get_primary()?;
        loop {
            let token = self.stream.current();
            if token.kind != TokenType::Operator {
                break;
            }
            let Some((op_precedence, associativity)) = binary_operator(token.value_bytes()) else {
                break;
            };
            if op_precedence < precedence {
                break;
            }
            let operator = String::from_utf8_lossy(token.value_bytes()).into_owned();
            self.enter_nesting_level()?;
            self.stream.next()?;
            let (expr1, depth1) =
                self.parse_expression(if associativity == Associativity::Left {
                    op_precedence + 1
                } else {
                    op_precedence
                })?;
            (expr, depth) = self.check_depth(
                Node::Binary(BinaryNode::new(operator, expr, expr1)),
                depth.max(depth1),
            )?;
        }

        if precedence == 0 {
            self.nesting_level = nesting_level + 1;
            return self.parse_conditional_expression(expr, depth);
        }
        Ok((expr, depth))
    }

    fn get_primary(&mut self) -> Result<Deep, Error> {
        let token = self.stream.current();
        if token.kind == TokenType::Operator
            && let Some(precedence) = unary_precedence(token.value_bytes())
        {
            let operator = String::from_utf8_lossy(token.value_bytes()).into_owned();
            self.stream.next()?;
            let (expr, depth) = self.parse_expression(precedence)?;
            let expr = self.check_depth(Node::Unary(UnaryNode::new(operator, expr)), depth)?;
            return self.parse_postfix_expression(expr);
        }

        if token.test(TokenType::Punctuation, Some("(")) {
            self.stream.next()?;
            let expr = self.parse_expression(0)?;
            self.stream.expect(
                TokenType::Punctuation,
                Some(")"),
                Some("An opened parenthesis is not properly closed"),
            )?;
            return self.parse_postfix_expression(expr);
        }

        self.parse_primary_expression()
    }

    fn parse_conditional_expression(
        &mut self,
        mut expr: Node,
        mut depth: usize,
    ) -> Result<Deep, Error> {
        while self
            .stream
            .current()
            .test(TokenType::Punctuation, Some("??"))
        {
            self.enter_nesting_level()?;
            self.stream.next()?;
            let (expr2, depth2) = self.parse_expression(0)?;
            (expr, depth) = self.check_depth(
                Node::NullCoalesce(NullCoalesceNode::new(expr, expr2)),
                depth.max(depth2),
            )?;
        }

        while self
            .stream
            .current()
            .test(TokenType::Punctuation, Some("?"))
        {
            self.enter_nesting_level()?;
            self.stream.next()?;
            if self
                .stream
                .current()
                .test(TokenType::Punctuation, Some(":"))
            {
                self.stream.next()?;
                let (expr3, depth3) = self.parse_expression(0)?;
                (expr, depth) = self.check_depth(
                    Node::Conditional(ConditionalNode::short(expr, expr3)),
                    depth.max(depth3),
                )?;
                continue;
            }
            let (expr2, depth2) = self.parse_expression(0)?;
            let (expr3, depth3) = if self
                .stream
                .current()
                .test(TokenType::Punctuation, Some(":"))
            {
                self.stream.next()?;
                self.parse_expression(0)?
            } else {
                (Node::Constant(ConstantNode::new(Value::Null)), 1)
            };
            (expr, depth) = self.check_depth(
                Node::Conditional(ConditionalNode::new(expr, expr2, expr3)),
                depth.max(depth2).max(depth3),
            )?;
        }

        Ok((expr, depth))
    }

    fn parse_primary_expression(&mut self) -> Result<Deep, Error> {
        let token = self.stream.current().clone();
        let node = match token.kind {
            TokenType::Name => {
                let (node, postfix) = self.parse_name(&token)?;
                if !postfix {
                    return Ok(node);
                }
                node
            }
            TokenType::Number | TokenType::String => {
                self.stream.next()?;
                return Ok((Node::Constant(ConstantNode::new(token.value)), 1));
            }
            _ => {
                if token.test(TokenType::Punctuation, Some("[")) {
                    self.parse_array_expression()?
                } else if token.test(TokenType::Punctuation, Some("{")) {
                    self.parse_hash_expression()?
                } else {
                    return Err(unexpected_token(
                        token.kind,
                        &token.value_string(),
                        token.cursor(),
                        self.stream.expression(),
                    ));
                }
            }
        };
        self.parse_postfix_expression(node)
    }

    /// `$this->variables[$name] ??= $cursor`, the cursor `null` before
    /// `??`.
    fn read_variable(&mut self, name: &[u8], cursor: usize) {
        let cursor = (!self
            .stream
            .current()
            .test(TokenType::Punctuation, Some("??")))
        .then_some(cursor);
        match self
            .variables
            .iter_mut()
            .find(|(known, _)| known.as_bytes() == name)
        {
            Some((_, known)) => *known = known.or(cursor),
            None => self.variables.push((PhpString::from(name), cursor)),
        }
    }

    /// The name branch of `parsePrimaryExpression()`: a constant, a
    /// function call or a variable. The flag says if postfix operators
    /// follow. It is a separate function so that the frame of the
    /// recursive path (arrays, hashes) stays small.
    #[inline(never)]
    fn parse_name(&mut self, token: &crate::token::Token) -> Result<(Deep, bool), Error> {
        self.stream.next()?;
        let name = token.value_bytes();
        match name {
            b"true" | b"TRUE" => return Ok(((Node::Constant(ConstantNode::new(true)), 1), false)),
            b"false" | b"FALSE" => {
                return Ok(((Node::Constant(ConstantNode::new(false)), 1), false));
            }
            b"null" | b"NULL" => {
                return Ok(((Node::Constant(ConstantNode::new(Value::Null)), 1), false));
            }
            _ => {}
        }
        let node = if self.stream.current().value.identical(&Value::from("(")) {
            if self.flags & IGNORE_UNKNOWN_FUNCTIONS == 0 && !self.functions.contains(name) {
                let mut message = b"The function \"".to_vec();
                message.extend_from_slice(name);
                message.extend_from_slice(b"\" does not exist.");
                return Err(Error::syntax_with_proposals(
                    message,
                    token.cursor(),
                    self.expression(),
                    Some((name, &self.functions.names())),
                ));
            }
            if let Some(function) = self.functions.get(name) {
                function.trigger_deprecation();
            }
            let (arguments, depth) = self.parse_arguments()?;
            let arguments = Node::Node(arguments);
            self.check_depth(
                Node::Function(FunctionNode::new(PhpString::from(name), arguments)),
                depth,
            )?
        } else {
            self.read_variable(name, token.cursor());
            let compiled_name = if self.flags & IGNORE_UNKNOWN_VARIABLES == 0 {
                let value = &token.value;
                if !self.names.values().any(|n| n.identical(value)) {
                    if self
                        .stream
                        .current()
                        .test(TokenType::Punctuation, Some("??"))
                    {
                        return Ok((
                            (
                                Node::NullCoalescedName(NullCoalescedNameNode::new(
                                    PhpString::from(name),
                                )),
                                1,
                            ),
                            false,
                        ));
                    }
                    let mut message = b"Variable \"".to_vec();
                    message.extend_from_slice(name);
                    message.extend_from_slice(b"\" is not valid.");
                    let proposals: Vec<PhpString> = self
                        .names
                        .values()
                        .filter_map(Value::to_php_string)
                        .collect();
                    return Err(Error::syntax_with_proposals(
                        message,
                        token.cursor(),
                        self.expression(),
                        Some((name, &proposals)),
                    ));
                }
                // is the name used in the compiled code different
                // from the name used in the expression?
                match self
                    .names
                    .iter()
                    .find(|(_, n)| loose_equals(n, value))
                    .map(|(k, _)| k)
                {
                    Some(Key::Str(key)) => key.clone(),
                    _ => PhpString::from(name),
                }
            } else {
                PhpString::from(name)
            };
            (Node::Name(NameNode::new(compiled_name)), 1)
        };
        Ok((node, true))
    }

    fn parse_array_expression(&mut self) -> Result<Deep, Error> {
        self.stream.expect(
            TokenType::Punctuation,
            Some("["),
            Some("An array element was expected"),
        )?;
        let mut node = ArrayNode::new();
        let mut below = 0;
        let mut first = true;
        while !self
            .stream
            .current()
            .test(TokenType::Punctuation, Some("]"))
        {
            if !first {
                self.stream.expect(
                    TokenType::Punctuation,
                    Some(","),
                    Some("An array element must be followed by a comma"),
                )?;
                // trailing ,?
                if self
                    .stream
                    .current()
                    .test(TokenType::Punctuation, Some("]"))
                {
                    break;
                }
            }
            first = false;
            let (element, depth) = self.parse_expression(0)?;
            below = below.max(depth);
            node.add_element(element, None);
        }
        self.stream.expect(
            TokenType::Punctuation,
            Some("]"),
            Some("An opened array is not properly closed"),
        )?;
        self.check_depth(Node::Array(node), below)
    }

    fn parse_hash_expression(&mut self) -> Result<Deep, Error> {
        self.stream.expect(
            TokenType::Punctuation,
            Some("{"),
            Some("A hash element was expected"),
        )?;
        let mut node = ArrayNode::new();
        let mut below = 0;
        let mut first = true;
        while !self
            .stream
            .current()
            .test(TokenType::Punctuation, Some("}"))
        {
            if !first {
                self.stream.expect(
                    TokenType::Punctuation,
                    Some(","),
                    Some("A hash value must be followed by a comma"),
                )?;
                // trailing ,?
                if self
                    .stream
                    .current()
                    .test(TokenType::Punctuation, Some("}"))
                {
                    break;
                }
            }
            first = false;

            // a hash key can be:
            //
            //  * a number -- 12
            //  * a string -- 'a'
            //  * a name, which is equivalent to a string -- a
            //  * an expression, which must be enclosed in parentheses -- (1 + 2)
            let current = self.stream.current();
            let (key, key_depth) = if current.test(TokenType::String, None)
                || current.test(TokenType::Name, None)
                || current.test(TokenType::Number, None)
            {
                let key = Node::Constant(ConstantNode::new(current.value.clone()));
                self.stream.next()?;
                (key, 1)
            } else if current.test(TokenType::Punctuation, Some("(")) {
                self.parse_expression(0)?
            } else {
                let mut message = format!(
                    "A hash key must be a quoted string, a number, a name, or an expression enclosed in parentheses (unexpected token \"{}\" of value \"",
                    current.kind.as_str()
                )
                .into_bytes();
                message.extend_from_slice(current.value_string().as_bytes());
                message.extend_from_slice(b"\".");
                return Err(Error::syntax(message, current.cursor(), self.expression()));
            };

            self.stream.expect(
                TokenType::Punctuation,
                Some(":"),
                Some("A hash key must be followed by a colon (:)"),
            )?;
            let (value, depth) = self.parse_expression(0)?;
            below = below.max(key_depth).max(depth);
            node.add_element(value, Some(key));
        }
        self.stream.expect(
            TokenType::Punctuation,
            Some("}"),
            Some("An opened hash is not properly closed"),
        )?;
        self.check_depth(Node::Array(node), below)
    }

    fn parse_postfix_expression(&mut self, (mut node, mut depth): Deep) -> Result<Deep, Error> {
        loop {
            let token = self.stream.current().clone();
            if token.kind != TokenType::Punctuation {
                break;
            }
            let value = token.value_bytes();
            if value == b"." || value == b"?." {
                self.enter_nesting_level()?;
                let is_null_safe = value == b"?.";
                self.stream.next()?;
                let token = self.stream.current().clone();
                if token.test(TokenType::Punctuation, Some("[")) {
                    if !is_null_safe {
                        return Err(Error::syntax(
                            "Expected name.",
                            token.cursor(),
                            self.expression(),
                        ));
                    }
                    self.stream.next()?;
                    let (arg, arg_depth) = self.parse_expression(0)?;
                    self.stream
                        .expect(TokenType::Punctuation, Some("]"), None)?;
                    let array_call = GetAttrNode::with_null_safe(
                        node,
                        arg,
                        ArrayNode::arguments(),
                        GetAttrType::Array,
                        true,
                    );
                    (node, depth) =
                        self.check_depth(Node::GetAttr(array_call), depth.max(arg_depth))?;
                } else {
                    self.stream.next()?;
                    // Operators like "not" and "matches" are valid method or
                    // property names: the lexer reads them as operators
                    // first. Other types (strings, numbers) are not names.
                    if token.kind != TokenType::Name
                        && (token.kind != TokenType::Operator
                            || match_name(token.value_bytes(), 0)
                                != Some(token.value_bytes().len()))
                    {
                        return Err(Error::syntax(
                            "Expected name.",
                            token.cursor(),
                            self.expression(),
                        ));
                    }
                    let arg = ConstantNode::with(token.value, true, is_null_safe);
                    let mut arguments = ArrayNode::arguments();
                    let kind = if self
                        .stream
                        .current()
                        .test(TokenType::Punctuation, Some("("))
                    {
                        let (nodes, arguments_depth) = self.parse_arguments()?;
                        for n in nodes {
                            arguments.add_element(n, None);
                        }
                        depth = depth.max(arguments_depth);
                        GetAttrType::Method
                    } else {
                        GetAttrType::Property
                    };
                    let call = GetAttrNode::new(node, arg, arguments, kind);
                    (node, depth) = self.check_depth(Node::GetAttr(call), depth)?;
                }
            } else if value == b"[" {
                self.enter_nesting_level()?;
                self.stream.next()?;
                let (arg, arg_depth) = self.parse_expression(0)?;
                self.stream
                    .expect(TokenType::Punctuation, Some("]"), None)?;
                let array_call =
                    GetAttrNode::new(node, arg, ArrayNode::arguments(), GetAttrType::Array);
                (node, depth) =
                    self.check_depth(Node::GetAttr(array_call), depth.max(arg_depth))?;
            } else {
                break;
            }
        }
        Ok((node, depth))
    }

    /// `parseArguments()`: the arguments, and the depth of a node that
    /// holds them.
    fn parse_arguments(&mut self) -> Result<(Vec<Node>, usize), Error> {
        let mut args = Vec::new();
        let mut below = 0;
        self.stream.expect(
            TokenType::Punctuation,
            Some("("),
            Some("A list of arguments must begin with an opening parenthesis"),
        )?;
        while !self
            .stream
            .current()
            .test(TokenType::Punctuation, Some(")"))
        {
            if !args.is_empty() {
                self.stream.expect(
                    TokenType::Punctuation,
                    Some(","),
                    Some("Arguments must be separated by a comma"),
                )?;
            }
            let (arg, depth) = self.parse_expression(0)?;
            below = below.max(depth);
            args.push(arg);
        }
        self.stream.expect(
            TokenType::Punctuation,
            Some(")"),
            Some("A list of arguments must be closed by a parenthesis"),
        )?;
        Ok((args, below + 1))
    }
}
