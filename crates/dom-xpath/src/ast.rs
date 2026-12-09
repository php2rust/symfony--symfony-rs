//! XPath 1.0's grammar (sections 2 and 3): an expression as a tree.
//!
//! Upstream: none

use crate::error::XPathError;
use crate::lexer::Token;

/// An axis (section 2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Ancestor,
    AncestorOrSelf,
    Attribute,
    Child,
    Descendant,
    DescendantOrSelf,
    Following,
    FollowingSibling,
    Namespace,
    Parent,
    Preceding,
    PrecedingSibling,
    #[expect(clippy::enum_variant_names, reason = "`Self` is a keyword")]
    SelfAxis,
}

impl Axis {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "ancestor" => Self::Ancestor,
            "ancestor-or-self" => Self::AncestorOrSelf,
            "attribute" => Self::Attribute,
            "child" => Self::Child,
            "descendant" => Self::Descendant,
            "descendant-or-self" => Self::DescendantOrSelf,
            "following" => Self::Following,
            "following-sibling" => Self::FollowingSibling,
            "namespace" => Self::Namespace,
            "parent" => Self::Parent,
            "preceding" => Self::Preceding,
            "preceding-sibling" => Self::PrecedingSibling,
            "self" => Self::SelfAxis,
            _ => return None,
        })
    }
}

/// A node test (section 2.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeTest {
    /// `*`, `prefix:*` or a `QName` (`local` `None` for `*`).
    Name {
        prefix: Option<String>,
        local: Option<String>,
    },
    Node,
    Text,
    Comment,
    ProcessingInstruction(Option<String>),
}

/// A location step.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub axis: Axis,
    pub test: NodeTest,
    pub predicates: Vec<Expr>,
}

/// Where a path starts.
#[derive(Debug, Clone, PartialEq)]
pub enum Start {
    /// `/...`: the root of the context node's document.
    Root,
    /// A relative location path: the context node.
    Context,
    /// A filter expression: its node-set.
    Filter(Box<Expr>),
}

/// A binary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Or,
    And,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Plus,
    Minus,
    Multiply,
    Div,
    Mod,
    Union,
}

/// An expression.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Binary(BinaryOp, Box<Self>, Box<Self>),
    Negate(Box<Self>),
    Path {
        start: Start,
        steps: Vec<Step>,
    },
    /// A primary expression with predicates.
    Filter(Box<Self>, Vec<Self>),
    Literal(String),
    Number(f64),
    Variable(String),
    Call(String, Vec<Self>),
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.pos).cloned();
        self.pos += 1;
        token
    }

    fn expect(&mut self, token: &Token) -> Result<(), XPathError> {
        if self.peek() == Some(token) {
            self.pos += 1;
            Ok(())
        } else {
            Err(XPathError::Invalid)
        }
    }

    fn binary(
        &mut self,
        operand: fn(&mut Self) -> Result<Expr, XPathError>,
        op: fn(&Token) -> Option<BinaryOp>,
    ) -> Result<Expr, XPathError> {
        let mut left = operand(self)?;
        while let Some(o) = self.peek().and_then(op) {
            self.pos += 1;
            let right = operand(self)?;
            left = Expr::Binary(o, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn or_expr(&mut self) -> Result<Expr, XPathError> {
        self.binary(Self::and_expr, |t| {
            (t == &Token::Or).then_some(BinaryOp::Or)
        })
    }

    fn and_expr(&mut self) -> Result<Expr, XPathError> {
        self.binary(Self::equality_expr, |t| {
            (t == &Token::And).then_some(BinaryOp::And)
        })
    }

    fn equality_expr(&mut self) -> Result<Expr, XPathError> {
        self.binary(Self::relational_expr, |t| match t {
            Token::Equal => Some(BinaryOp::Equal),
            Token::NotEqual => Some(BinaryOp::NotEqual),
            _ => None,
        })
    }

    fn relational_expr(&mut self) -> Result<Expr, XPathError> {
        self.binary(Self::additive_expr, |t| match t {
            Token::Less => Some(BinaryOp::Less),
            Token::LessEqual => Some(BinaryOp::LessEqual),
            Token::Greater => Some(BinaryOp::Greater),
            Token::GreaterEqual => Some(BinaryOp::GreaterEqual),
            _ => None,
        })
    }

    fn additive_expr(&mut self) -> Result<Expr, XPathError> {
        self.binary(Self::multiplicative_expr, |t| match t {
            Token::Plus => Some(BinaryOp::Plus),
            Token::Minus => Some(BinaryOp::Minus),
            _ => None,
        })
    }

    fn multiplicative_expr(&mut self) -> Result<Expr, XPathError> {
        self.binary(Self::unary_expr, |t| match t {
            Token::Multiply => Some(BinaryOp::Multiply),
            Token::Div => Some(BinaryOp::Div),
            Token::Mod => Some(BinaryOp::Mod),
            _ => None,
        })
    }

    fn unary_expr(&mut self) -> Result<Expr, XPathError> {
        if self.peek() == Some(&Token::Minus) {
            self.pos += 1;
            return Ok(Expr::Negate(Box::new(self.unary_expr()?)));
        }
        self.binary(Self::path_expr, |t| {
            (t == &Token::Pipe).then_some(BinaryOp::Union)
        })
    }

    fn path_expr(&mut self) -> Result<Expr, XPathError> {
        match self.peek() {
            Some(
                Token::LParen
                | Token::Literal(_)
                | Token::Number(_)
                | Token::Variable(_)
                | Token::FunctionName(_),
            ) => {
                let primary = self.primary_expr()?;
                let predicates = self.predicates()?;
                let filter = if predicates.is_empty() {
                    primary
                } else {
                    Expr::Filter(Box::new(primary), predicates)
                };
                match self.peek() {
                    Some(Token::Slash) => {
                        self.pos += 1;
                        let steps = self.relative_steps()?;
                        Ok(Expr::Path {
                            start: Start::Filter(Box::new(filter)),
                            steps,
                        })
                    }
                    Some(Token::DoubleSlash) => {
                        self.pos += 1;
                        let mut steps = vec![descendant_or_self()];
                        steps.extend(self.relative_steps()?);
                        Ok(Expr::Path {
                            start: Start::Filter(Box::new(filter)),
                            steps,
                        })
                    }
                    _ => Ok(filter),
                }
            }
            Some(Token::Slash) => {
                self.pos += 1;
                let steps = if self.starts_step() {
                    self.relative_steps()?
                } else {
                    Vec::new()
                };
                Ok(Expr::Path {
                    start: Start::Root,
                    steps,
                })
            }
            Some(Token::DoubleSlash) => {
                self.pos += 1;
                let mut steps = vec![descendant_or_self()];
                steps.extend(self.relative_steps()?);
                Ok(Expr::Path {
                    start: Start::Root,
                    steps,
                })
            }
            _ => Ok(Expr::Path {
                start: Start::Context,
                steps: self.relative_steps()?,
            }),
        }
    }

    fn starts_step(&self) -> bool {
        matches!(
            self.peek(),
            Some(
                Token::Dot
                    | Token::DotDot
                    | Token::At
                    | Token::AxisName(_)
                    | Token::NameTest { .. }
                    | Token::NodeType(_)
            )
        )
    }

    fn relative_steps(&mut self) -> Result<Vec<Step>, XPathError> {
        let mut steps = vec![self.step()?];
        loop {
            match self.peek() {
                Some(Token::Slash) => {
                    self.pos += 1;
                    steps.push(self.step()?);
                }
                Some(Token::DoubleSlash) => {
                    self.pos += 1;
                    steps.push(descendant_or_self());
                    steps.push(self.step()?);
                }
                _ => return Ok(steps),
            }
        }
    }

    fn step(&mut self) -> Result<Step, XPathError> {
        match self.peek() {
            Some(Token::Dot) => {
                self.pos += 1;
                return Ok(Step {
                    axis: Axis::SelfAxis,
                    test: NodeTest::Node,
                    predicates: Vec::new(),
                });
            }
            Some(Token::DotDot) => {
                self.pos += 1;
                return Ok(Step {
                    axis: Axis::Parent,
                    test: NodeTest::Node,
                    predicates: Vec::new(),
                });
            }
            _ => {}
        }
        let axis = match self.peek() {
            Some(Token::At) => {
                self.pos += 1;
                Axis::Attribute
            }
            Some(Token::AxisName(name)) => {
                let axis = Axis::from_name(name).ok_or(XPathError::Invalid)?;
                self.pos += 1;
                self.expect(&Token::ColonColon)?;
                axis
            }
            _ => Axis::Child,
        };
        let test = match self.next() {
            Some(Token::NameTest { prefix, local }) => NodeTest::Name { prefix, local },
            Some(Token::NodeType(kind)) => {
                self.expect(&Token::LParen)?;
                let test = match kind.as_str() {
                    "node" => NodeTest::Node,
                    "text" => NodeTest::Text,
                    "comment" => NodeTest::Comment,
                    _ => match self.peek() {
                        Some(Token::Literal(target)) => {
                            let target = target.clone();
                            self.pos += 1;
                            if self.peek() != Some(&Token::RParen) {
                                return Err(XPathError::MissingClosingBrace);
                            }
                            NodeTest::ProcessingInstruction(Some(target))
                        }
                        Some(Token::RParen) => NodeTest::ProcessingInstruction(None),
                        _ => return Err(XPathError::StartOfLiteral),
                    },
                };
                self.expect(&Token::RParen)?;
                test
            }
            _ => return Err(XPathError::Invalid),
        };
        Ok(Step {
            axis,
            test,
            predicates: self.predicates()?,
        })
    }

    fn predicates(&mut self) -> Result<Vec<Expr>, XPathError> {
        let mut predicates = Vec::new();
        while self.peek() == Some(&Token::LBracket) {
            self.pos += 1;
            predicates.push(self.or_expr()?);
            if self.peek() != Some(&Token::RBracket) {
                return Err(XPathError::InvalidPredicate);
            }
            self.pos += 1;
        }
        Ok(predicates)
    }

    fn primary_expr(&mut self) -> Result<Expr, XPathError> {
        match self.next() {
            Some(Token::LParen) => {
                let expr = self.or_expr()?;
                self.expect(&Token::RParen)?;
                Ok(expr)
            }
            Some(Token::Literal(s)) => Ok(Expr::Literal(s)),
            Some(Token::Number(n)) => Ok(Expr::Number(n)),
            Some(Token::Variable(v)) => Ok(Expr::Variable(v)),
            Some(Token::FunctionName(name)) => {
                self.expect(&Token::LParen)?;
                let mut args = Vec::new();
                if self.peek() != Some(&Token::RParen) {
                    args.push(self.or_expr()?);
                    while self.peek() == Some(&Token::Comma) {
                        self.pos += 1;
                        args.push(self.or_expr()?);
                    }
                }
                self.expect(&Token::RParen)?;
                Ok(Expr::Call(name, args))
            }
            _ => Err(XPathError::Invalid),
        }
    }
}

const fn descendant_or_self() -> Step {
    Step {
        axis: Axis::DescendantOrSelf,
        test: NodeTest::Node,
        predicates: Vec::new(),
    }
}

/// The expression of the tokens.
pub fn parse(tokens: Vec<Token>) -> Result<Expr, XPathError> {
    if tokens.is_empty() {
        return Err(XPathError::Invalid);
    }
    let mut parser = Parser { tokens, pos: 0 };
    let expr = parser.or_expr()?;
    if parser.pos == parser.tokens.len() {
        Ok(expr)
    } else {
        Err(XPathError::Invalid)
    }
}
