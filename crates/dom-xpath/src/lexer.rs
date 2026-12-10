//! XPath 1.0's lexical structure (section 3.7): the expression as
//! tokens, with the rules that tell a name test from an operator name,
//! a function name, a node type or an axis name.
//!
//! Upstream: none

use crate::error::XPathError;

/// A token of an expression.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    LParen,
    RParen,
    LBracket,
    RBracket,
    Dot,
    DotDot,
    At,
    Comma,
    ColonColon,
    Slash,
    DoubleSlash,
    Pipe,
    Plus,
    Minus,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    /// `*` as the multiply operator.
    Multiply,
    And,
    Or,
    Mod,
    Div,
    /// `*`, `prefix:*` or a `QName` in a step.
    NameTest {
        prefix: Option<String>,
        local: Option<String>,
    },
    /// `node`, `text`, `comment` or `processing-instruction` before `(`.
    NodeType(String),
    /// A `QName` before `(`.
    FunctionName(String),
    /// An `NCName` before `::`.
    AxisName(String),
    Literal(String),
    Number(f64),
    /// `$name`.
    Variable(String),
}

impl Token {
    /// Whether a `*` or an `NCName` after this token is an operator
    /// (XPath 1.0 section 3.7, first disambiguation rule).
    const fn makes_operator(&self) -> bool {
        !matches!(
            self,
            Self::At
                | Self::ColonColon
                | Self::LParen
                | Self::LBracket
                | Self::Comma
                | Self::Slash
                | Self::DoubleSlash
                | Self::Pipe
                | Self::Plus
                | Self::Minus
                | Self::Equal
                | Self::NotEqual
                | Self::Less
                | Self::LessEqual
                | Self::Greater
                | Self::GreaterEqual
                | Self::Multiply
                | Self::And
                | Self::Or
                | Self::Mod
                | Self::Div
        )
    }
}

fn is_name_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '\u{B7}')
}

struct Lexer<'a> {
    chars: Vec<char>,
    pos: usize,
    tokens: Vec<Token>,
    _source: &'a str,
}

impl Lexer<'_> {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.pos + ahead).copied()
    }

    fn skip_space(&mut self) {
        while self
            .peek(0)
            .is_some_and(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
        {
            self.pos += 1;
        }
    }

    fn ncname(&mut self) -> String {
        let start = self.pos;
        while self.peek(0).is_some_and(is_name_char) {
            self.pos += 1;
        }
        self.chars
            .get(start..self.pos)
            .unwrap_or_default()
            .iter()
            .collect()
    }

    fn operator_expected(&self) -> bool {
        self.tokens.last().is_some_and(Token::makes_operator)
    }

    /// The next non-space character from the current position.
    fn next_significant(&self) -> Option<char> {
        let mut at = self.pos;
        while let Some(c) = self.chars.get(at) {
            if !matches!(c, ' ' | '\t' | '\n' | '\r') {
                return Some(*c);
            }
            at += 1;
        }
        None
    }

    fn next_is_colon_colon(&self) -> bool {
        let mut at = self.pos;
        while self
            .chars
            .get(at)
            .is_some_and(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
        {
            at += 1;
        }
        self.chars.get(at) == Some(&':') && self.chars.get(at + 1) == Some(&':')
    }

    fn number(&mut self) -> Result<f64, XPathError> {
        let start = self.pos;
        while self.peek(0).is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.peek(0) == Some('.') {
            self.pos += 1;
            while self.peek(0).is_some_and(|c| c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        // libxml reads an exponent too (`1e3`)
        if matches!(self.peek(0), Some('e' | 'E'))
            && (self.peek(1).is_some_and(|c| c.is_ascii_digit())
                || (matches!(self.peek(1), Some('+' | '-'))
                    && self.peek(2).is_some_and(|c| c.is_ascii_digit())))
        {
            self.pos += 2;
            while self.peek(0).is_some_and(|c| c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        let text: String = self
            .chars
            .get(start..self.pos)
            .unwrap_or_default()
            .iter()
            .collect();
        text.parse().map_err(|_| XPathError::Invalid)
    }

    #[expect(clippy::too_many_lines, reason = "one match over the token kinds")]
    fn run(mut self) -> Result<Vec<Token>, XPathError> {
        loop {
            self.skip_space();
            let Some(c) = self.peek(0) else {
                return Ok(self.tokens);
            };
            let token = match c {
                '(' => {
                    self.pos += 1;
                    Token::LParen
                }
                ')' => {
                    self.pos += 1;
                    Token::RParen
                }
                '[' => {
                    self.pos += 1;
                    Token::LBracket
                }
                ']' => {
                    self.pos += 1;
                    Token::RBracket
                }
                '@' => {
                    self.pos += 1;
                    Token::At
                }
                ',' => {
                    self.pos += 1;
                    Token::Comma
                }
                '|' => {
                    self.pos += 1;
                    Token::Pipe
                }
                '+' => {
                    self.pos += 1;
                    Token::Plus
                }
                '-' => {
                    self.pos += 1;
                    Token::Minus
                }
                '=' => {
                    self.pos += 1;
                    Token::Equal
                }
                '!' if self.peek(1) == Some('=') => {
                    self.pos += 2;
                    Token::NotEqual
                }
                '<' | '>' => {
                    self.pos += 1;
                    let equal = self.peek(0) == Some('=');
                    if equal {
                        self.pos += 1;
                    }
                    match (c, equal) {
                        ('<', false) => Token::Less,
                        ('<', true) => Token::LessEqual,
                        (_, false) => Token::Greater,
                        (_, true) => Token::GreaterEqual,
                    }
                }
                '/' => {
                    self.pos += 1;
                    if self.peek(0) == Some('/') {
                        self.pos += 1;
                        Token::DoubleSlash
                    } else {
                        Token::Slash
                    }
                }
                ':' if self.peek(1) == Some(':') => {
                    self.pos += 2;
                    Token::ColonColon
                }
                '.' if self.peek(1) == Some('.') => {
                    self.pos += 2;
                    Token::DotDot
                }
                '.' if self.peek(1).is_some_and(|d| d.is_ascii_digit()) => {
                    Token::Number(self.number()?)
                }
                '.' => {
                    self.pos += 1;
                    Token::Dot
                }
                '0'..='9' => Token::Number(self.number()?),
                '"' | '\'' => {
                    self.pos += 1;
                    let start = self.pos;
                    while self.peek(0).is_some_and(|q| q != c) {
                        self.pos += 1;
                    }
                    if self.peek(0).is_none() {
                        return Err(XPathError::UnfinishedLiteral);
                    }
                    let text = self
                        .chars
                        .get(start..self.pos)
                        .unwrap_or_default()
                        .iter()
                        .collect();
                    self.pos += 1;
                    Token::Literal(text)
                }
                '$' => {
                    self.pos += 1;
                    if !self.peek(0).is_some_and(is_name_start) {
                        return Err(XPathError::Invalid);
                    }
                    let mut name = self.ncname();
                    if self.peek(0) == Some(':') && self.peek(1).is_some_and(is_name_start) {
                        self.pos += 1;
                        name.push(':');
                        name.push_str(&self.ncname());
                    }
                    Token::Variable(name)
                }
                '*' => {
                    self.pos += 1;
                    if self.operator_expected() {
                        Token::Multiply
                    } else {
                        Token::NameTest {
                            prefix: None,
                            local: None,
                        }
                    }
                }
                c if is_name_start(c) => self.name()?,
                _ => return Err(XPathError::Invalid),
            };
            self.tokens.push(token);
        }
    }

    fn name(&mut self) -> Result<Token, XPathError> {
        let name = self.ncname();
        if self.operator_expected() {
            return match name.as_str() {
                "and" => Ok(Token::And),
                "or" => Ok(Token::Or),
                "mod" => Ok(Token::Mod),
                "div" => Ok(Token::Div),
                _ => Err(XPathError::Invalid),
            };
        }
        if self.next_is_colon_colon() {
            return Ok(Token::AxisName(name));
        }
        // a QName or `prefix:*`
        if self.peek(0) == Some(':') && self.peek(1) != Some(':') {
            if self.peek(1) == Some('*') {
                self.pos += 2;
                return Ok(Token::NameTest {
                    prefix: Some(name),
                    local: None,
                });
            }
            if self.peek(1).is_some_and(is_name_start) {
                self.pos += 1;
                let local = self.ncname();
                if self.next_significant() == Some('(') {
                    return Ok(Token::FunctionName(format!("{name}:{local}")));
                }
                return Ok(Token::NameTest {
                    prefix: Some(name),
                    local: Some(local),
                });
            }
            return Err(XPathError::Invalid);
        }
        if self.next_significant() == Some('(') {
            return Ok(
                if matches!(
                    name.as_str(),
                    "node" | "text" | "comment" | "processing-instruction"
                ) {
                    Token::NodeType(name)
                } else {
                    Token::FunctionName(name)
                },
            );
        }
        Ok(Token::NameTest {
            prefix: None,
            local: Some(name),
        })
    }
}

/// The tokens of an expression.
pub fn tokenize(expression: &str) -> Result<Vec<Token>, XPathError> {
    Lexer {
        chars: expression.chars().collect(),
        pos: 0,
        tokens: Vec::new(),
        _source: expression,
    }
    .run()
}
