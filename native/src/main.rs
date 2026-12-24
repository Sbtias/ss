use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as JsonValue};
use std::cell::RefCell;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::rc::Rc;

#[derive(Debug, Clone)]
struct LangError {
    message: String,
    line: usize,
    col: usize,
}
impl LangError {
    fn new(message: impl Into<String>, line: usize, col: usize) -> Self {
        Self { message: message.into(), line, col }
    }
    fn plain(message: impl Into<String>) -> Self {
        Self::new(message, 0, 0)
    }
}
type Result<T> = std::result::Result<T, LangError>;

#[derive(Debug, Clone, PartialEq)]
enum TokenKind {
    Number(String),
    String(String),
    Ident(String),
    Symbol(String),
    Eof,
}
#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    line: usize,
    col: usize,
}
impl Token {
    fn symbol(&self, value: &str) -> bool {
        matches!(&self.kind, TokenKind::Symbol(s) if s == value)
    }
    fn ident(&self, value: &str) -> bool {
        matches!(&self.kind, TokenKind::Ident(s) if s == value)
    }
}

fn lex(source: &str) -> Result<Vec<Token>> {
    let chars: Vec<char> = source.chars().collect();
    let (mut i, mut line, mut col) = (0usize, 1usize, 1usize);
    let mut tokens = Vec::new();

    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            col = 1;
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            col += 1;
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
                col += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            let start_line = line;
            let start_col = col;
            i += 2;
            col += 2;
            let mut closed = false;
            while i < chars.len() {
                if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '/' {
                    i += 2;
                    col += 2;
                    closed = true;
                    break;
                }
                if chars[i] == '\n' {
                    line += 1;
                    col = 1;
                    i += 1;
                } else {
                    i += 1;
                    col += 1;
                }
            }
            if !closed {
                return Err(LangError::new("Unclosed block comment", start_line, start_col));
            }
            continue;
        }

        let start_line = line;
        let start_col = col;
        let kind = if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
                col += 1;
            }
            if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                i += 1;
                col += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                    col += 1;
                }
            }
            TokenKind::Number(chars[start..i].iter().collect())
        } else if c == '"' || c == '\'' {
            let quote = c;
            i += 1;
            col += 1;
            let mut value = String::new();
            let mut closed = false;
            while i < chars.len() {
                let current = chars[i];
                if current == quote {
                    i += 1;
                    col += 1;
                    closed = true;
                    break;
                }
                if current == '\n' {
                    return Err(LangError::new("Unclosed string literal", start_line, start_col));
                }
                if current == '\\' {
                    i += 1;
                    col += 1;
                    if i >= chars.len() {
                        break;
                    }
                    value.push(match chars[i] {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        '\\' => '\\',
                        '"' => '"',
                        '\'' => '\'',
                        other => other,
                    });
                } else {
                    value.push(current);
                }
                i += 1;
                col += 1;
            }
            if !closed {
                return Err(LangError::new("Unclosed string literal", start_line, start_col));
            }
            TokenKind::String(value)
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
                col += 1;
            }
            TokenKind::Ident(chars[start..i].iter().collect())
        } else {
            let pair = if i + 1 < chars.len() {
                format!("{}{}", chars[i], chars[i + 1])
            } else {
                String::new()
            };
            if ["==", "!=", "<=", ">=", "&&", "||", "->"].contains(&pair.as_str()) {
                i += 2;
                col += 2;
                TokenKind::Symbol(pair)
            } else if "{}()[],;.+-*/%<>=!:".contains(c) {
                i += 1;
                col += 1;
                TokenKind::Symbol(c.to_string())
            } else {
                return Err(LangError::new(format!("Unexpected character '{c}'"), line, col));
            }
        };
        tokens.push(Token { kind, line: start_line, col: start_col });
    }
    tokens.push(Token { kind: TokenKind::Eof, line, col });
    Ok(tokens)
}

const BUILTIN_TYPES: &[&str] = &[
    "int8", "int16", "int32", "int64", "float32", "float64", "double",
    "string", "bool", "dict", "void",
];
fn is_builtin_type(name: &str) -> bool {
    BUILTIN_TYPES.contains(&name)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum Literal {
    Int(i64),
    Float(f64),
    String(String),
    Bool(bool),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
enum Expr {
    Literal(Literal),
    Variable(String),
    Unary { op: String, value: Box<Expr> },
    Binary { op: String, left: Box<Expr>, right: Box<Expr> },
    Assign { target: Box<Expr>, value: Box<Expr> },
    Call { callee: Box<Expr>, args: Vec<Expr> },
    Get { object: Box<Expr>, name: String },
    Dict(Vec<(String, Expr)>),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Parameter {
    name: String,
    typ: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
enum Stmt {
    Use(String),
    Let { name: String, typ: Option<String>, value: Expr },
    LetProperty { target: Expr, value: Expr },
    Function {
        name: String,
        params: Vec<Parameter>,
        return_type: Option<String>,
        body: Vec<Stmt>,
        visibility: String,
    },
    Enum { name: String, members: Vec<(String, Literal)> },
    Class { name: String, members: Vec<Stmt> },
    If { condition: Expr, yes: Vec<Stmt>, no: Option<Vec<Stmt>> },
    While { condition: Expr, body: Vec<Stmt> },
    Return(Option<Expr>),
    Block(Vec<Stmt>),
    Expression(Expr),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Program {
    body: Vec<Stmt>,
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
}
impl Parser {
    fn new(source: &str) -> Result<Self> {
        Ok(Self { tokens: lex(source)?, position: 0 })
    }
    fn current(&self) -> &Token {
        &self.tokens[self.position]
    }
    fn advance(&mut self) -> Token {
        let token = self.tokens[self.position].clone();
        if !matches!(&token.kind, TokenKind::Eof) {
            self.position += 1;
        }
        token
    }
    fn error<T>(&self, message: impl Into<String>) -> Result<T> {
        Err(LangError::new(message, self.current().line, self.current().col))
    }
    fn eat_symbol(&mut self, value: &str) -> bool {
        if self.current().symbol(value) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn expect_symbol(&mut self, value: &str) -> Result<()> {
        if self.eat_symbol(value) {
            Ok(())
        } else {
            self.error(format!("Expected '{value}'"))
        }
    }
    fn take_ident(&mut self) -> Result<String> {
        match self.advance() {
            Token { kind: TokenKind::Ident(name), .. } => Ok(name),
            _ => self.error("Expected an identifier"),
        }
    }
    fn expect_semicolon(&mut self) -> Result<()> {
        self.expect_symbol(";")
            .map_err(|e| LangError::new("Expected ';' at end of statement", e.line, e.col))
    }
    fn parse(mut self) -> Result<Program> {
        let mut body = Vec::new();
        while !matches!(&self.current().kind, TokenKind::Eof) {
            body.push(self.statement()?);
        }
        Ok(Program { body })
    }
    fn block(&mut self) -> Result<Vec<Stmt>> {
        self.expect_symbol("{")?;
        let mut body = Vec::new();
        while !self.current().symbol("}") {
            if matches!(self.current().kind, TokenKind::Eof) {
                return self.error("Unclosed block");
            }
            body.push(self.statement()?);
        }
        self.expect_symbol("}")?;
        Ok(body)
    }
    fn statement(&mut self) -> Result<Stmt> {
        if self.current().ident("use") {
            self.advance();
            let module = match self.advance().kind {
                TokenKind::String(value) => value,
                _ => return self.error("Expected a quoted module name after 'use'"),
            };
            self.expect_semicolon()?;
            return Ok(Stmt::Use(module));
        }
        if self.current().ident("let") {
            return self.let_statement();
        }

        let visibility = if self.current().ident("pv") {
            self.advance();
            Some("private".to_string())
        } else if self.current().ident("pb") {
            self.advance();
            Some("public".to_string())
        } else {
            None
        };
        if self.current().ident("fn") {
            return self.function_statement(visibility.unwrap_or_else(|| "private".to_string()));
        }
        if visibility.is_some() {
            return self.error("'pv' and 'pb' can only be used before a function");
        }
        if self.current().ident("enum") {
            return self.enum_statement();
        }
        if self.current().ident("class") {
            return self.class_statement();
        }
        if self.current().ident("if") {
            self.advance();
            let condition = self.expression(0)?;
            let yes = self.block()?;
            let no = if self.current().ident("else") {
                self.advance();
                Some(self.block()?)
            } else {
                None
            };
            return Ok(Stmt::If { condition, yes, no });
        }
        if self.current().ident("while") {
            self.advance();
            let condition = self.expression(0)?;
            let body = self.block()?;
            return Ok(Stmt::While { condition, body });
        }
        if self.current().ident("return") {
            self.advance();
            let value = if self.current().symbol(";") { None } else { Some(self.expression(0)?) };
            self.expect_semicolon()?;
            return Ok(Stmt::Return(value));
        }
        if self.current().symbol("{") {
            return Ok(Stmt::Block(self.block()?));
        }

        let value = self.expression(0)?;
        self.expect_semicolon()?;
        Ok(Stmt::Expression(value))
    }
    fn let_statement(&mut self) -> Result<Stmt> {
        self.advance();
        let first = self.take_ident()?;
        let mut name = first.clone();
        let mut typ = None;
        if is_builtin_type(&first) {
            typ = Some(first);
            name = self.take_ident()?;
        } else if self.eat_symbol(":") {
            typ = Some(self.take_ident()?);
        } else if matches!(&self.current().kind, TokenKind::Ident(_)) {
            typ = Some(first);
            name = self.take_ident()?;
        }

        let mut target = Expr::Variable(name.clone());
        while self.eat_symbol(".") {
            target = Expr::Get { object: Box::new(target), name: self.take_ident()? };
        }
        self.expect_symbol("=")?;
        let value = self.expression(0)?;
        self.expect_semicolon()?;
        if matches!(&target, Expr::Get { .. }) {
            Ok(Stmt::LetProperty { target, value })
        } else {
            Ok(Stmt::Let { name, typ, value })
        }
    }
    fn function_statement(&mut self, visibility: String) -> Result<Stmt> {
        self.advance();
        let name = self.take_ident()?;
        self.expect_symbol("(")?;
        let mut params = Vec::new();
        if !self.current().symbol(")") {
            loop {
                let first = self.take_ident()?;
                let parameter = if is_builtin_type(&first) {
                    Parameter { name: self.take_ident()?, typ: Some(first) }
                } else if matches!(&self.current().kind, TokenKind::Ident(t) if is_builtin_type(t)) {
                    Parameter { name: first, typ: Some(self.take_ident()?) }
                } else {
                    Parameter { name: first, typ: None }
                };
                params.push(parameter);
                if !self.eat_symbol(",") {
                    break;
                }
            }
        }
        self.expect_symbol(")")?;
        let return_type = if self.eat_symbol("->") { Some(self.take_ident()?) } else { None };
        let body = self.block()?;
        Ok(Stmt::Function { name, params, return_type, body, visibility })
    }
    fn enum_statement(&mut self) -> Result<Stmt> {
        self.advance();
        let name = self.take_ident()?;
        self.expect_symbol("{")?;
        let mut members = Vec::new();
        while !self.current().symbol("}") {
            if matches!(self.current().kind, TokenKind::Eof) {
                return self.error("Unclosed enum");
            }
            let member = self.take_ident()?;
            let value = if self.eat_symbol(":") {
                match self.advance().kind {
                    TokenKind::String(value) => Literal::String(value),
                    TokenKind::Number(value) if value.contains('.') => {
                        Literal::Float(value.parse().map_err(|_| LangError::plain("Invalid enum number"))?)
                    }
                    TokenKind::Number(value) => {
                        Literal::Int(value.parse().map_err(|_| LangError::plain("Invalid enum integer"))?)
                    }
                    TokenKind::Ident(value) if value == "true" => Literal::Bool(true),
                    TokenKind::Ident(value) if value == "false" => Literal::Bool(false),
                    _ => return self.error("Enum values must be literal strings, numbers, or booleans"),
                }
            } else {
                Literal::String(member.clone())
            };
            members.push((member, value));
            if !self.eat_symbol(",") && !self.current().symbol("}") {
                return self.error("Expected ',' or '}' in enum");
            }
        }
        self.expect_symbol("}")?;
        Ok(Stmt::Enum { name, members })
    }
    fn class_statement(&mut self) -> Result<Stmt> {
        self.advance();
        let name = self.take_ident()?;
        self.expect_symbol("{")?;
        let mut members = Vec::new();
        while !self.current().symbol("}") {
            if matches!(self.current().kind, TokenKind::Eof) {
                return self.error("Unclosed class");
            }
            let member = self.statement()?;
            if !matches!(&member, Stmt::Let { .. } | Stmt::Function { .. }) {
                return self.error("Classes can contain fields and methods only");
            }
            members.push(member);
        }
        self.expect_symbol("}")?;
        Ok(Stmt::Class { name, members })
    }
    fn precedence(op: &str) -> Option<u8> {
        match op {
            "=" => Some(1),
            "||" => Some(2),
            "&&" => Some(3),
            "==" | "!=" => Some(4),
            "<" | ">" | "<=" | ">=" => Some(5),
            "+" | "-" => Some(6),
            "*" | "/" | "%" => Some(7),
            _ => None,
        }
    }
    fn expression(&mut self, min_precedence: u8) -> Result<Expr> {
        let token = self.advance();
        let mut left = match token.kind {
            TokenKind::Number(value) if value.contains('.') => {
                Expr::Literal(Literal::Float(value.parse().map_err(|_| LangError::new("Invalid number", token.line, token.col))?))
            }
            TokenKind::Number(value) => {
                Expr::Literal(Literal::Int(value.parse().map_err(|_| LangError::new("Invalid integer", token.line, token.col))?))
            }
            TokenKind::String(value) => Expr::Literal(Literal::String(value)),
            TokenKind::Ident(value) if value == "true" => Expr::Literal(Literal::Bool(true)),
            TokenKind::Ident(value) if value == "false" => Expr::Literal(Literal::Bool(false)),
            TokenKind::Ident(value) => Expr::Variable(value),
            TokenKind::Symbol(op) if op == "-" || op == "!" => {
                Expr::Unary { op, value: Box::new(self.expression(8)?) }
            }
            TokenKind::Symbol(op) if op == "(" => {
                let value = self.expression(0)?;
                self.expect_symbol(")")?;
                value
            }
            TokenKind::Symbol(op) if op == "{" => {
                let mut pairs = Vec::new();
                if !self.current().symbol("}") {
                    loop {
                        let key = match self.advance().kind {
                            TokenKind::String(value) => value,
                            TokenKind::Number(value) => value,
                            TokenKind::Ident(value) => value,
                            _ => return self.error("Invalid dictionary key"),
                        };
                        self.expect_symbol(":")?;
                        pairs.push((key, self.expression(0)?));
                        if !self.eat_symbol(",") {
                            break;
                        }
                    }
                }
                self.expect_symbol("}")?;
                Expr::Dict(pairs)
            }
            _ => return Err(LangError::new("Expected an expression", token.line, token.col)),
        };

        loop {
            if self.eat_symbol("(") {
                let mut args = Vec::new();
                if !self.current().symbol(")") {
                    loop {
                        args.push(self.expression(0)?);
                        if !self.eat_symbol(",") {
                            break;
                        }
                    }
                }
                self.expect_symbol(")")?;
                left = Expr::Call { callee: Box::new(left), args };
                continue;
            }
            if self.eat_symbol(".") {
                left = Expr::Get { object: Box::new(left), name: self.take_ident()? };
                continue;
            }
            let op = match &self.current().kind {
                TokenKind::Symbol(value) => value.clone(),
                _ => break,
            };
            let Some(precedence) = Self::precedence(&op) else { break };
            if precedence < min_precedence {
                break;
            }
            self.advance();
            let next_min = if op == "=" { precedence } else { precedence + 1 };
            let right = self.expression(next_min)?;
            left = if op == "=" {
                Expr::Assign { target: Box::new(left), value: Box::new(right) }
            } else {
                Expr::Binary { op, left: Box::new(left), right: Box::new(right) }
            };
        }
        Ok(left)
    }
}

type EnvRef = Rc<RefCell<Environment>>;
#[derive(Clone)]
struct Environment {
    values: HashMap<String, Value>,
    parent: Option<EnvRef>,
}
impl Environment {
    fn new(parent: Option<EnvRef>) -> EnvRef {
        Rc::new(RefCell::new(Self { values: HashMap::new(), parent }))
    }
}
fn env_define(env: &EnvRef, name: String, value: Value) {
    env.borrow_mut().values.insert(name, value);
}
fn env_get(env: &EnvRef, name: &str) -> Option<Value> {
    let (value, parent) = {
        let borrowed = env.borrow();
        (borrowed.values.get(name).cloned(), borrowed.parent.clone())
    };
    value.or_else(|| parent.and_then(|parent_env| env_get(&parent_env, name)))
}
fn env_has(env: &EnvRef, name: &str) -> bool {
    let (has, parent) = {
        let borrowed = env.borrow();
        (borrowed.values.contains_key(name), borrowed.parent.clone())
    };
    has || parent.is_some_and(|parent_env| env_has(&parent_env, name))
}
fn env_assign(env: &EnvRef, name: &str, value: Value) {
    let (exists, parent) = {
        let borrowed = env.borrow();
        (borrowed.values.contains_key(name), borrowed.parent.clone())
    };
    if exists {
        env.borrow_mut().values.insert(name.to_string(), value);
    } else if let Some(parent_env) = parent {
        if env_has(&parent_env, name) {
            env_assign(&parent_env, name, value);
        } else {
            env.borrow_mut().values.insert(name.to_string(), value);
        }
    } else {
        env.borrow_mut().values.insert(name.to_string(), value);
    }
}

type DictRef = Rc<RefCell<HashMap<String, Value>>>;
type LangkitRef = Rc<RefCell<LangkitState>>;

struct LangkitState {
    name: String,
    extension: String,
    keywords: Vec<String>,
    types: Vec<String>,
    operators: Vec<String>,
    rules: Vec<(String, String)>,
}
impl Default for LangkitState {
    fn default() -> Self {
        Self {
            name: "NewLanguage".into(),
            extension: ".lang".into(),
            keywords: Vec::new(),
            types: Vec::new(),
            operators: Vec::new(),
            rules: Vec::new(),
        }
    }
}

#[derive(Clone)]
enum Builtin {
    Print(bool),
    Input,
    Len,
    Str,
    Int,
    Float,
    MathSqrt,
    MathPow,
    MathFloor,
    MathCeil,
    MathAbs,
    ConsoleStartsWith,
    StringStartsWith(String),
    DictGet(DictRef),
    DictSet(DictRef),
    DictRemove(DictRef),
    DictHas(DictRef),
    DictKeys(DictRef),
    DictValues(DictRef),
    DictSize(DictRef),
    LangkitCreate(LangkitRef),
    LangkitKeyword(LangkitRef),
    LangkitType(LangkitRef),
    LangkitOperator(LangkitRef),
    LangkitRule(LangkitRef),
    LangkitBuild(LangkitRef),
    LangkitTokenize(LangkitRef),
    LangkitSave(LangkitRef),
    GuiUnavailable(&'static str),
}

struct FunctionValue {
    params: Vec<Parameter>,
    return_type: Option<String>,
    body: Vec<Stmt>,
    closure: EnvRef,
    visibility: String,
}
struct ClassValue {
    name: String,
    fields: Vec<(String, Option<String>, Expr)>,
    methods: HashMap<String, Rc<FunctionValue>>,
    closure: EnvRef,
}
struct InstanceValue {
    class: Rc<ClassValue>,
    fields: HashMap<String, Value>,
}
#[derive(Clone)]
enum Value {
    Int(i64),
    Float(f64),
    String(String),
    Bool(bool),
    Nil,
    Dict(DictRef),
    Array(Rc<RefCell<Vec<Value>>>),
    Function(Rc<FunctionValue>),
    Class(Rc<ClassValue>),
    Instance(Rc<RefCell<InstanceValue>>),
    BoundMethod(Rc<RefCell<InstanceValue>>, Rc<FunctionValue>),
    EnumMember { enum_name: String, member: String, value: Box<Value> },
    Builtin(Builtin),
}
impl Value {
    fn display(&self) -> String {
        match self {
            Value::Int(value) => value.to_string(),
            Value::Float(value) => {
                if value.is_finite() && value.fract() == 0.0 {
                    format!("{value:.1}")
                } else {
                    value.to_string()
                }
            }
            Value::String(value) => value.clone(),
            Value::Bool(value) => if *value { "True".into() } else { "False".into() },
            Value::Nil => "None".into(),
            Value::Dict(map) => {
                let items = map.borrow().iter().map(|(k, v)| format!("'{}': {}", k, v.display())).collect::<Vec<_>>();
                format!("{{{}}}", items.join(", "))
            }
            Value::Array(values) => format!("[{}]", values.borrow().iter().map(Value::display).collect::<Vec<_>>().join(", ")),
            Value::Function(_) => "<function>".into(),
            Value::Class(class) => format!("<class {}>", class.name),
            Value::Instance(instance) => format!("<{} instance>", instance.borrow().class.name),
            Value::BoundMethod(_, _) => "<bound method>".into(),
            Value::EnumMember { value, .. } => value.display(),
            Value::Builtin(_) => "<built-in function>".into(),
        }
    }
    fn numeric(&self) -> Option<f64> {
        match self {
            Value::Int(value) => Some(*value as f64),
            Value::Float(value) => Some(*value),
            _ => None,
        }
    }
    fn truthy(&self) -> bool {
        match self {
            Value::Nil => false,
            Value::Bool(value) => *value,
            Value::Int(value) => *value != 0,
            Value::Float(value) => *value != 0.0,
            Value::String(value) => !value.is_empty(),
            _ => true,
        }
    }
}
fn dict(entries: Vec<(String, Value)>) -> Value {
    Value::Dict(Rc::new(RefCell::new(entries.into_iter().collect())))
}
fn value_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => a == b,
        (Value::Float(a), Value::Float(b)) => a == b,
        (Value::Int(a), Value::Float(b)) | (Value::Float(b), Value::Int(a)) => (*a as f64) == *b,
        (Value::String(a), Value::String(b)) => a == b,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Nil, Value::Nil) => true,
        (Value::EnumMember { enum_name: an, member: am, .. }, Value::EnumMember { enum_name: bn, member: bm, .. }) => an == bn && am == bm,
        _ => false,
    }
}

enum Flow {
    Normal,
    Return(Value),
    Break,
    Continue,
}

struct Engine {
    globals: EnvRef,
    output: String,
    langkit: LangkitRef,
}
impl Engine {
    fn new() -> Self {
        let globals = Environment::new(None);
        let langkit = Rc::new(RefCell::new(LangkitState::default()));
        let engine = Self { globals: globals.clone(), output: String::new(), langkit: langkit.clone() };

        let mut math = vec![
            ("sqrt".into(), Value::Builtin(Builtin::MathSqrt)),
            ("pow".into(), Value::Builtin(Builtin::MathPow)),
            ("floor".into(), Value::Builtin(Builtin::MathFloor)),
            ("ceil".into(), Value::Builtin(Builtin::MathCeil)),
            ("abs".into(), Value::Builtin(Builtin::MathAbs)),
            ("pi".into(), Value::Float(std::f64::consts::PI)),
        ];
        env_define(&globals, "math".into(), dict(std::mem::take(&mut math)));

        let app = dict(vec![("new".into(), Value::Builtin(Builtin::GuiUnavailable("console.to_app")) )]);
        let game = dict(vec![("new".into(), Value::Builtin(Builtin::GuiUnavailable("console.to_game")) )]);
        let console = dict(vec![
            ("to_app".into(), app),
            ("to_game".into(), game),
            ("println".into(), Value::Builtin(Builtin::Print(true))),
            ("print".into(), Value::Builtin(Builtin::Print(false))),
            ("input".into(), Value::Builtin(Builtin::Input)),
            ("startswith".into(), Value::Builtin(Builtin::ConsoleStartsWith)),
        ]);
        env_define(&globals, "console".into(), console);
        env_define(&globals, "print".into(), Value::Builtin(Builtin::Print(true)));
        env_define(&globals, "len".into(), Value::Builtin(Builtin::Len));
        env_define(&globals, "str".into(), Value::Builtin(Builtin::Str));
        env_define(&globals, "int".into(), Value::Builtin(Builtin::Int));
        env_define(&globals, "float".into(), Value::Builtin(Builtin::Float));
        env_define(&globals, "langkit".into(), dict(vec![
            ("create".into(), Value::Builtin(Builtin::LangkitCreate(langkit.clone()))),
            ("keyword".into(), Value::Builtin(Builtin::LangkitKeyword(langkit.clone()))),
            ("type".into(), Value::Builtin(Builtin::LangkitType(langkit.clone()))),
            ("operator".into(), Value::Builtin(Builtin::LangkitOperator(langkit.clone()))),
            ("rule".into(), Value::Builtin(Builtin::LangkitRule(langkit.clone()))),
            ("tokenize".into(), Value::Builtin(Builtin::LangkitTokenize(langkit.clone()))),
            ("build".into(), Value::Builtin(Builtin::LangkitBuild(langkit.clone()))),
            ("save".into(), Value::Builtin(Builtin::LangkitSave(langkit.clone()))),
        ]));
        engine
    }
    fn runtime_error<T>(&self, message: impl Into<String>) -> Result<T> {
        Err(LangError::plain(message))
    }
    fn run(&mut self, program: &Program) -> Result<()> {
        match self.exec_block(&program.body, self.globals.clone())? {
            Flow::Normal => Ok(()),
            Flow::Return(_) => self.runtime_error("'return' cannot be used outside a function"),
            Flow::Break => self.runtime_error("'break' cannot be used outside a loop"),
            Flow::Continue => self.runtime_error("'continue' cannot be used outside a loop"),
        }
    }
    fn exec_block(&mut self, body: &[Stmt], env: EnvRef) -> Result<Flow> {
        for statement in body {
            match self.exec_stmt(statement, env.clone())? {
                Flow::Normal => {}
                signal => return Ok(signal),
            }
        }
        Ok(Flow::Normal)
    }
    fn exec_stmt(&mut self, statement: &Stmt, env: EnvRef) -> Result<Flow> {
        match statement {
            Stmt::Use(_) => Ok(Flow::Normal),
            Stmt::Let { name, typ, value } => {
                let mut result = self.eval(value, env.clone())?;
                if let Some(type_name) = typ {
                    result = self.coerce_input(result, type_name)?;
                    self.check_type(&result, type_name)?;
                }
                env_define(&env, name.clone(), result);
                Ok(Flow::Normal)
            }
            Stmt::LetProperty { target, value } => {
                let result = self.eval(value, env.clone())?;
                match target {
                    Expr::Get { object, name } => {
                        let object_value = self.eval(object, env)?;
                        self.set_property(object_value, name, result)?;
                        Ok(Flow::Normal)
                    }
                    _ => self.runtime_error("Property declaration requires an object property"),
                }
            }
            Stmt::Function { name, params, return_type, body, visibility } => {
                let function = FunctionValue {
                    params: params.clone(),
                    return_type: return_type.clone(),
                    body: body.clone(),
                    closure: env.clone(),
                    visibility: visibility.clone(),
                };
                env_define(&env, name.clone(), Value::Function(Rc::new(function)));
                Ok(Flow::Normal)
            }
            Stmt::Enum { name, members } => {
                let values = members.iter().map(|(member, literal)| {
                    let value = Self::literal_value(literal);
                    (member.clone(), Value::EnumMember {
                        enum_name: name.clone(),
                        member: member.clone(),
                        value: Box::new(value),
                    })
                }).collect();
                env_define(&env, name.clone(), dict(values));
                Ok(Flow::Normal)
            }
            Stmt::Class { name, members } => {
                let mut fields = Vec::new();
                let mut methods = HashMap::new();
                for member in members {
                    match member {
                        Stmt::Let { name, typ, value } => fields.push((name.clone(), typ.clone(), value.clone())),
                        Stmt::Function { name, params, return_type, body, visibility } => {
                            methods.insert(name.clone(), Rc::new(FunctionValue {
                                params: params.clone(),
                                return_type: return_type.clone(),
                                body: body.clone(),
                                closure: env.clone(),
                                visibility: visibility.clone(),
                            }));
                        }
                        _ => return self.runtime_error("Invalid class member"),
                    }
                }
                env_define(&env, name.clone(), Value::Class(Rc::new(ClassValue {
                    name: name.clone(), fields, methods, closure: env.clone(),
                })));
                Ok(Flow::Normal)
            }
            Stmt::If { condition, yes, no } => {
                if self.eval(condition, env.clone())?.truthy() {
                    self.exec_block(yes, Environment::new(Some(env)))
                } else if let Some(otherwise) = no {
                    self.exec_block(otherwise, Environment::new(Some(env)))
                } else {
                    Ok(Flow::Normal)
                }
            }
            Stmt::While { condition, body } => {
                let mut iterations = 0usize;
                loop {
                    if !self.eval(condition, env.clone())?.truthy() {
                        break;
                    }
                    match self.exec_block(body, Environment::new(Some(env.clone())))? {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                        Flow::Break => break,
                    }
                    iterations += 1;
                    if iterations > 1_000_000 {
                        return self.runtime_error("Loop limit reached (1,000,000 iterations)");
                    }
                }
                Ok(Flow::Normal)
            }
            Stmt::Return(value) => Ok(Flow::Return(match value {
                Some(expression) => self.eval(expression, env)?,
                None => Value::Nil,
            })),
            Stmt::Block(body) => self.exec_block(body, Environment::new(Some(env))),
            Stmt::Expression(expression) => {
                match expression {
                    Expr::Variable(name) if name == "break" => Ok(Flow::Break),
                    Expr::Variable(name) if name == "continue" => Ok(Flow::Continue),
                    _ => {
                        self.eval(expression, env)?;
                        Ok(Flow::Normal)
                    }
                }
            }
        }
    }
    fn literal_value(literal: &Literal) -> Value {
        match literal {
            Literal::Int(value) => Value::Int(*value),
            Literal::Float(value) => Value::Float(*value),
            Literal::String(value) => Value::String(value.clone()),
            Literal::Bool(value) => Value::Bool(*value),
        }
    }
    fn coerce_input(&self, value: Value, type_name: &str) -> Result<Value> {
        if let Value::String(text) = &value {
            if ["int8", "int16", "int32", "int64"].contains(&type_name) {
                return text.trim().parse::<i64>().map(Value::Int)
                    .map_err(|_| LangError::plain(format!("Input value '{text}' is not a valid {type_name}")));
            }
            if ["float32", "float64", "double"].contains(&type_name) {
                return text.trim().parse::<f64>().map(Value::Float)
                    .map_err(|_| LangError::plain(format!("Input value '{text}' is not a valid {type_name}")));
            }
        }
        if ["float32", "float64", "double"].contains(&type_name) {
            if let Value::Int(number) = value {
                return Ok(Value::Float(number as f64));
            }
        }
        Ok(value)
    }
    fn check_type(&self, value: &Value, type_name: &str) -> Result<()> {
        let valid = match type_name {
            "string" => matches!(&value, Value::String(_)),
            "bool" => matches!(value, Value::Bool(_)),
            "int8" => matches!(value, Value::Int(n) if (-128..=127).contains(n)),
            "int16" => matches!(value, Value::Int(n) if (-32768..=32767).contains(n)),
            "int32" => matches!(value, Value::Int(n) if (i32::MIN as i64..=i32::MAX as i64).contains(n)),
            "int64" => matches!(value, Value::Int(_)),
            "float32" | "float64" | "double" => matches!(value, Value::Int(_) | Value::Float(_)),
            "dict" => matches!(value, Value::Dict(_)),
            "void" => matches!(&value, Value::Nil),
            other => match value {
                Value::Class(class) => class.name == other,
                Value::Instance(instance) => instance.borrow().class.name == other,
                Value::EnumMember { enum_name, .. } => enum_name == other,
                _ => false,
            },
        };
        if valid {
            Ok(())
        } else {
            self.runtime_error(format!("Value {} does not match type {type_name}", value.display()))
        }
    }
    fn eval(&mut self, expression: &Expr, env: EnvRef) -> Result<Value> {
        match expression {
            Expr::Literal(value) => Ok(Self::literal_value(value)),
            Expr::Variable(name) => env_get(&env, name)
                .ok_or_else(|| LangError::plain(format!("Undefined name: {name}"))),
            Expr::Dict(pairs) => {
                let mut entries = Vec::new();
                for (key, value) in pairs {
                    entries.push((key.clone(), self.eval(value, env.clone())?));
                }
                Ok(dict(entries))
            }
            Expr::Unary { op, value } => {
                let result = self.eval(value, env)?;
                match (op.as_str(), result) {
                    ("-", Value::Int(number)) => number.checked_neg().map(Value::Int)
                        .ok_or_else(|| LangError::plain("Integer overflow")),
                    ("-", Value::Float(number)) => Ok(Value::Float(-number)),
                    ("!", value) => Ok(Value::Bool(!value.truthy())),
                    _ => self.runtime_error("Unary '-' requires a number"),
                }
            }
            Expr::Binary { op, left, right } => {
                let a = self.eval(left, env.clone())?;
                if op == "&&" {
                    return if a.truthy() { Ok(Value::Bool(self.eval(right, env)?.truthy())) } else { Ok(Value::Bool(false)) };
                }
                if op == "||" {
                    return if a.truthy() { Ok(Value::Bool(true)) } else { Ok(Value::Bool(self.eval(right, env)?.truthy())) };
                }
                let b = self.eval(right, env)?;
                self.binary(op, a, b)
            }
            Expr::Assign { target, value } => {
                let result = self.eval(value, env.clone())?;
                match target.as_ref() {
                    Expr::Variable(name) => {
                        env_assign(&env, name, result.clone());
                        Ok(result)
                    }
                    Expr::Get { object, name } => {
                        let object_value = self.eval(object, env)?;
                        self.set_property(object_value, name, result.clone())?;
                        Ok(result)
                    }
                    _ => self.runtime_error("Assignment target must be a variable or object property"),
                }
            }
            Expr::Get { object, name } => {
                let object_value = self.eval(object, env)?;
                self.get_property(object_value, name)
            }
            Expr::Call { callee, args } => {
                let function = self.eval(callee, env.clone())?;
                let mut values = Vec::new();
                for argument in args {
                    values.push(self.eval(argument, env.clone())?);
                }
                self.call(function, values)
            }
        }
    }
    fn binary(&self, op: &str, left: Value, right: Value) -> Result<Value> {
        if op == "==" {
            return Ok(Value::Bool(value_equal(&left, &right)));
        }
        if op == "!=" {
            return Ok(Value::Bool(!value_equal(&left, &right)));
        }
        if op == "+" {
            if let (Some(a), Some(b)) = (left.numeric(), right.numeric()) {
                return Ok(Self::numeric_result(op, left, right, a, b));
            }
            if matches!(&left, Value::String(_)) || matches!(&right, Value::String(_)) {
                return Ok(Value::String(left.display() + &right.display()));
            }
            return self.runtime_error("Operator '+' requires numbers or at least one string");
        }
        if ["-", "*", "/", "%"].contains(&op) {
            let (Some(a), Some(b)) = (left.numeric(), right.numeric()) else {
                return self.runtime_error("Arithmetic operators require numbers");
            };
            if (op == "/" || op == "%") && b == 0.0 {
                return self.runtime_error("Division by zero");
            }
            return Ok(Self::numeric_result(op, left, right, a, b));
        }
        if ["<", ">", "<=", ">="].contains(&op) {
            let ordering = match (&left, &right) {
                (Value::String(a), Value::String(b)) => Some(a.cmp(b)),
                _ => match (left.numeric(), right.numeric()) {
                    (Some(a), Some(b)) => a.partial_cmp(&b),
                    _ => None,
                },
            };
            let Some(ordering) = ordering else {
                return self.runtime_error("Comparison requires two numbers or two strings");
            };
            return Ok(Value::Bool(match op {
                "<" => ordering.is_lt(),
                ">" => ordering.is_gt(),
                "<=" => !ordering.is_gt(),
                _ => !ordering.is_lt(),
            }));
        }
        self.runtime_error(format!("Unknown operator '{op}'"))
    }
    fn numeric_result(op: &str, left: Value, right: Value, a: f64, b: f64) -> Value {
        let both_int = matches!((&left, &right), (Value::Int(_), Value::Int(_)));
        if both_int && op != "/" {
            let (Value::Int(x), Value::Int(y)) = (left, right) else { unreachable!() };
            return match op {
                "+" => x.checked_add(y).map(Value::Int).unwrap_or(Value::Float(a + b)),
                "-" => x.checked_sub(y).map(Value::Int).unwrap_or(Value::Float(a - b)),
                "*" => x.checked_mul(y).map(Value::Int).unwrap_or(Value::Float(a * b)),
                "%" => Value::Int(x % y),
                _ => Value::Float(a + b),
            };
        }
        Value::Float(match op {
            "+" => a + b,
            "-" => a - b,
            "*" => a * b,
            "/" => a / b,
            "%" => a % b,
            _ => a + b,
        })
    }
    fn get_property(&self, object: Value, name: &str) -> Result<Value> {
        match object {
            Value::Dict(map) => {
                if let Some(value) = map.borrow().get(name).cloned() {
                    return Ok(value);
                }
                let method = match name {
                    "get" => Some(Builtin::DictGet(map.clone())),
                    "set" => Some(Builtin::DictSet(map.clone())),
                    "remove" => Some(Builtin::DictRemove(map.clone())),
                    "has" => Some(Builtin::DictHas(map.clone())),
                    "keys" => Some(Builtin::DictKeys(map.clone())),
                    "values" => Some(Builtin::DictValues(map.clone())),
                    "size" => Some(Builtin::DictSize(map.clone())),
                    _ => None,
                };
                method.map(Value::Builtin)
                    .ok_or_else(|| LangError::plain(format!("Unknown property: {name}")))
            }
            Value::String(value) if name == "startswith" => {
                Ok(Value::Builtin(Builtin::StringStartsWith(value)))
            }
            Value::Instance(instance) => {
                let borrowed = instance.borrow();
                if let Some(value) = borrowed.fields.get(name).cloned() {
                    return Ok(value);
                }
                borrowed.class.methods.get(name).cloned()
                    .map(|function| Value::BoundMethod(instance.clone(), function))
                    .ok_or_else(|| LangError::plain(format!("Unknown property: {name}")))
            }
            _ => Err(LangError::plain(format!("Unknown property: {name}"))),
        }
    }
    fn set_property(&self, object: Value, name: &str, value: Value) -> Result<()> {
        match object {
            Value::Dict(map) => {
                map.borrow_mut().insert(name.to_string(), value);
                Ok(())
            }
            Value::Instance(instance) => {
                instance.borrow_mut().fields.insert(name.to_string(), value);
                Ok(())
            }
            _ => self.runtime_error("Property assignment target must be a table or object"),
        }
    }
    fn call(&mut self, callee: Value, args: Vec<Value>) -> Result<Value> {
        match callee {
            Value::Builtin(builtin) => self.call_builtin(builtin, args),
            Value::Function(function) => self.call_function(function, args, None),
            Value::BoundMethod(instance, function) => self.call_function(function, args, Some(instance)),
            Value::Class(class) => {
                if !args.is_empty() {
                    return self.runtime_error("Class construction does not accept arguments");
                }
                let instance = Rc::new(RefCell::new(InstanceValue { class: class.clone(), fields: HashMap::new() }));
                for (name, type_name, expression) in &class.fields {
                    let mut value = self.eval(expression, class.closure.clone())?;
                    if let Some(type_name) = type_name {
                        value = self.coerce_input(value, type_name)?;
                        self.check_type(&value, type_name)?;
                    }
                    instance.borrow_mut().fields.insert(name.clone(), value);
                }
                Ok(Value::Instance(instance))
            }
            _ => self.runtime_error("Value is not callable"),
        }
    }
    fn call_function(
        &mut self,
        function: Rc<FunctionValue>,
        args: Vec<Value>,
        instance: Option<Rc<RefCell<InstanceValue>>>,
    ) -> Result<Value> {
        if args.len() != function.params.len() {
            return self.runtime_error(format!(
                "Wrong number of arguments: expected {}, got {}",
                function.params.len(), args.len()
            ));
        }
        let local = Environment::new(Some(function.closure.clone()));
        if let Some(instance) = instance {
            env_define(&local, "this".into(), Value::Instance(instance));
        }
        for (parameter, value) in function.params.iter().zip(args.into_iter()) {
            let mut value = value;
            if let Some(type_name) = &parameter.typ {
                value = self.coerce_input(value, type_name)?;
                self.check_type(&value, type_name)?;
            }
            env_define(&local, parameter.name.clone(), value);
        }
        match self.exec_block(&function.body, local)? {
            Flow::Return(value) => {
                if let Some(return_type) = &function.return_type {
                    if return_type == "void" && !matches!(value, Value::Nil) {
                        return self.runtime_error("A void function cannot return a value");
                    }
                    if return_type != "void" {
                        self.check_type(&value, return_type)?;
                    }
                }
                Ok(value)
            }
            Flow::Normal => {
                if let Some(return_type) = &function.return_type {
                    if return_type != "void" {
                        return self.runtime_error(format!("Function must return {return_type}"));
                    }
                }
                Ok(Value::Nil)
            }
            Flow::Break => self.runtime_error("'break' cannot escape a function"),
            Flow::Continue => self.runtime_error("'continue' cannot escape a function"),
        }
    }
    fn call_builtin(&mut self, builtin: Builtin, args: Vec<Value>) -> Result<Value> {
        let require = |count: usize, got: usize| -> Result<()> {
            if count == got { Ok(()) } else { Err(LangError::plain(format!("Expected {count} argument(s), got {got}"))) }
        };
        match builtin {
            Builtin::Print(newline) => {
                let text = args.iter().map(Value::display).collect::<Vec<_>>().join(" ");
                self.output.push_str(&text);
                if newline { self.output.push('\n'); }
                Ok(Value::Nil)
            }
            Builtin::Input => {
                if args.len() > 1 {
                    return self.runtime_error("console.input accepts zero or one prompt string");
                }
                let prompt = args.first().map(Value::display).unwrap_or_default();
                print!("{}", self.output);
                self.output.clear();
                print!("{prompt}");
                io::stdout().flush().ok();
                let mut line = String::new();
                io::stdin().read_line(&mut line).map_err(|error| LangError::plain(format!("Could not read input: {error}")))?;
                while line.ends_with('\n') || line.ends_with('\r') { line.pop(); }
                Ok(Value::String(line))
            }
            Builtin::Len => {
                require(1, args.len())?;
                match &args[0] {
                    Value::String(value) => Ok(Value::Int(value.chars().count() as i64)),
                    Value::Dict(value) => Ok(Value::Int(value.borrow().len() as i64)),
                    Value::Array(value) => Ok(Value::Int(value.borrow().len() as i64)),
                    _ => self.runtime_error("len expects a string, dictionary, or array"),
                }
            }
            Builtin::Str => {
                require(1, args.len())?;
                Ok(Value::String(args[0].display()))
            }
            Builtin::Int => {
                require(1, args.len())?;
                match &args[0] {
                    Value::Int(value) => Ok(Value::Int(*value)),
                    Value::Float(value) => Ok(Value::Int(*value as i64)),
                    Value::String(value) => value.trim().parse::<i64>()
                        .map(Value::Int).map_err(|_| LangError::plain("Cannot convert string to int")),
                    _ => self.runtime_error("int expects a number or numeric string"),
                }
            }
            Builtin::Float => {
                require(1, args.len())?;
                match &args[0] {
                    Value::Int(value) => Ok(Value::Float(*value as f64)),
                    Value::Float(value) => Ok(Value::Float(*value)),
                    Value::String(value) => value.trim().parse::<f64>()
                        .map(Value::Float).map_err(|_| LangError::plain("Cannot convert string to float")),
                    _ => self.runtime_error("float expects a number or numeric string"),
                }
            }
            Builtin::MathSqrt | Builtin::MathFloor | Builtin::MathCeil | Builtin::MathAbs => {
                require(1, args.len())?;
                let Some(number) = args[0].numeric() else { return self.runtime_error("Math function expects a number"); };
                let result = match builtin.clone() {
                    Builtin::MathSqrt if number >= 0.0 => number.sqrt(),
                    Builtin::MathSqrt => return self.runtime_error("sqrt cannot take a negative number"),
                    Builtin::MathFloor => number.floor(),
                    Builtin::MathCeil => number.ceil(),
                    Builtin::MathAbs => number.abs(),
                    _ => unreachable!(),
                };
                Ok(Value::Float(result))
            }
            Builtin::MathPow => {
                require(2, args.len())?;
                let (Some(a), Some(b)) = (args[0].numeric(), args[1].numeric()) else {
                    return self.runtime_error("math.pow expects two numbers");
                };
                Ok(Value::Float(a.powf(b)))
            }
            Builtin::ConsoleStartsWith => {
                require(2, args.len())?;
                match (&args[0], &args[1]) {
                    (Value::String(value), Value::String(prefix)) => Ok(Value::Bool(value.starts_with(prefix))),
                    _ => self.runtime_error("console.startswith expects two strings"),
                }
            }
            Builtin::StringStartsWith(value) => {
                require(1, args.len())?;
                match &args[0] {
                    Value::String(prefix) => Ok(Value::Bool(value.starts_with(prefix))),
                    _ => self.runtime_error("startswith expects a string prefix"),
                }
            }
            Builtin::DictGet(map) => {
                if args.is_empty() || args.len() > 2 { return self.runtime_error("dict.get expects one or two arguments"); }
                Ok(map.borrow().get(&args[0].display()).cloned().unwrap_or_else(|| args.get(1).cloned().unwrap_or(Value::Nil)))
            }
            Builtin::DictSet(map) => {
                require(2, args.len())?;
                map.borrow_mut().insert(args[0].display(), args[1].clone());
                Ok(args[1].clone())
            }
            Builtin::DictRemove(map) => {
                require(1, args.len())?;
                Ok(map.borrow_mut().remove(&args[0].display()).unwrap_or(Value::Nil))
            }
            Builtin::DictHas(map) => {
                require(1, args.len())?;
                Ok(Value::Bool(map.borrow().contains_key(&args[0].display())))
            }
            Builtin::DictKeys(map) => {
                require(0, args.len())?;
                Ok(Value::Array(Rc::new(RefCell::new(map.borrow().keys().cloned().map(Value::String).collect()))))
            }
            Builtin::DictValues(map) => {
                require(0, args.len())?;
                Ok(Value::Array(Rc::new(RefCell::new(map.borrow().values().cloned().collect()))))
            }
            Builtin::DictSize(map) => {
                require(0, args.len())?;
                Ok(Value::Int(map.borrow().len() as i64))
            }
            Builtin::LangkitCreate(state) => {
                if args.is_empty() || args.len() > 2 { return self.runtime_error("langkit.create expects a name and optional extension"); }
                let mut state = state.borrow_mut();
                state.name = args[0].display();
                state.extension = args.get(1).map(Value::display).unwrap_or_else(|| ".lang".into());
                state.keywords.clear(); state.types.clear(); state.operators.clear(); state.rules.clear();
                Ok(Value::String(state.name.clone()))
            }
            Builtin::LangkitKeyword(state) => self.langkit_add_unique(state, args, "keywords"),
            Builtin::LangkitType(state) => self.langkit_add_unique(state, args, "types"),
            Builtin::LangkitOperator(state) => self.langkit_add_unique(state, args, "operators"),
            Builtin::LangkitRule(state) => {
                require(2, args.len())?;
                let name = args[0].display();
                let pattern = args[1].display();
                Regex::new(&pattern).map_err(|error| LangError::plain(format!("Invalid langkit regex: {error}")))?;
                state.borrow_mut().rules.push((name.clone(), pattern));
                Ok(Value::String(name))
            }
            Builtin::LangkitBuild(state) => {
                let json = Self::langkit_json(&state.borrow())?;
                Ok(Value::String(serde_json::to_string_pretty(&json).map_err(|error| LangError::plain(error.to_string()))?))
            }
            Builtin::LangkitTokenize(state) => {
                require(1, args.len())?;
                let source = args[0].display();
                let state = state.borrow();
                let mut tokens = Vec::new();
                let mut position = 0usize;
                let operators = {
                    let mut values = state.operators.clone();
                    values.sort_by_key(|value| std::cmp::Reverse(value.len()));
                    values
                };
                while position < source.len() {
                    let rest = &source[position..];
                    let Some(first_char) = rest.chars().next() else { break };
                    if first_char.is_whitespace() {
                        position += first_char.len_utf8();
                        continue;
                    }
                    if let Some(operator) = operators.iter().find(|op| rest.starts_with(op.as_str())) {
                        tokens.push(json!({"type":"OPERATOR","value":operator}));
                        position += operator.len();
                        continue;
                    }
                    let mut matched = false;
                    for (rule_name, pattern) in &state.rules {
                        let regex = Regex::new(&format!("^(?:{pattern})"))
                            .map_err(|error| LangError::plain(format!("Invalid langkit regex: {error}")))?;
                        if let Some(found) = regex.find(rest) {
                            if found.end() == 0 { continue; }
                            let value = found.as_str();
                            let kind = if rule_name == "identifier" && state.keywords.contains(&value.to_string()) {
                                "KEYWORD"
                            } else {
                                rule_name.as_str()
                            };
                            tokens.push(json!({"type":kind,"value":value}));
                            position += value.len();
                            matched = true;
                            break;
                        }
                    }
                    if !matched {
                        return self.runtime_error(format!("langkit tokenizer: no rule matches at byte position {position}"));
                    }
                }
                Ok(Value::String(serde_json::to_string(&tokens).map_err(|error| LangError::plain(error.to_string()))?))
            }
            Builtin::LangkitSave(state) => {
                require(1, args.len())?;
                let path = PathBuf::from(args[0].display());
                let data = Self::langkit_json(&state.borrow())?;
                let contents = serde_json::to_string_pretty(&data).map_err(|error| LangError::plain(error.to_string()))?;
                if let Some(parent) = path.parent() {
                    if !parent.as_os_str().is_empty() {
                        fs::create_dir_all(parent).map_err(|error| LangError::plain(format!("Cannot create folder: {error}")))?;
                    }
                }
                fs::write(&path, contents).map_err(|error| LangError::plain(format!("Cannot save {}: {error}", path.display())))?;
                Ok(Value::String(path.display().to_string()))
            }
            Builtin::GuiUnavailable(api) => self.runtime_error(format!(
                "{api} belongs to the legacy Tkinter UI API and is not available in the native Rust CLI yet. Use the WPF IDE for editing and running console programs."
            )),
        }
    }
    fn langkit_add_unique(&self, state: LangkitRef, args: Vec<Value>, target: &str) -> Result<Value> {
        if args.len() != 1 { return self.runtime_error("langkit.keyword/type/operator expects one string"); }
        let value = args[0].display();
        if value.is_empty() { return self.runtime_error("Language elements must not be empty"); }
        let mut state = state.borrow_mut();
        let list = match target {
            "keywords" => &mut state.keywords,
            "types" => &mut state.types,
            _ => &mut state.operators,
        };
        if !list.contains(&value) { list.push(value.clone()); }
        Ok(Value::String(value))
    }
    fn langkit_json(state: &LangkitState) -> Result<JsonValue> {
        Ok(json!({
            "format": "SBT-LANGUAGE-SPEC",
            "name": state.name,
            "extension": state.extension,
            "keywords": state.keywords,
            "types": state.types,
            "operators": state.operators,
            "rules": state.rules.iter().map(|(name, pattern)| json!({"name":name,"pattern":pattern})).collect::<Vec<_>>()
        }))
    }
}

fn load_source(path: &Path, seen: &mut Vec<PathBuf>) -> Result<String> {
    let canonical = fs::canonicalize(path)
        .map_err(|error| LangError::plain(format!("Cannot open {}: {error}", path.display())))?;
    if seen.contains(&canonical) {
        return Ok(String::new());
    }
    seen.push(canonical.clone());
    let source = fs::read_to_string(&canonical)
        .map_err(|error| LangError::plain(format!("Cannot read {}: {error}", canonical.display())))?;
    let import = Regex::new(r#"^\s*use\s+["']([^"']+)["']\s*;\s*(?://.*)?$"#).unwrap();
    let old_include = Regex::new(r#"^\s*--include\b"#).unwrap();
    let mut output = Vec::new();

    for (line_number, line) in source.lines().enumerate() {
        let trimmed = line.trim();
        if old_include.is_match(trimmed) {
            return Err(LangError::plain(format!(
                "Old --include syntax is not supported ({}:{}). Use: use \"module\";",
                canonical.display(), line_number + 1
            )));
        }
        if let Some(captures) = import.captures(trimmed) {
            let module = captures.get(1).map(|value| value.as_str()).unwrap_or_default();
            if module == "math" || module == "langkit" {
                continue;
            }
            let filename = if module.ends_with(".ss") { module.to_string() } else { format!("{module}.ss") };
            let mut candidates = Vec::new();
            if let Some(parent) = canonical.parent() {
                candidates.push(parent.join("libs").join(&filename));
                candidates.push(parent.join(&filename));
            }
            if let Ok(current) = env::current_dir() {
                candidates.push(current.join("libs").join(&filename));
            }
            let found = candidates.into_iter().find(|candidate| candidate.is_file())
                .ok_or_else(|| LangError::plain(format!(
                    "Library '{module}' not found. Expected {filename} in a libs folder."
                )))?;
            output.push(load_source(&found, seen)?);
        } else {
            output.push(line.to_string());
        }
    }
    Ok(output.join("\n"))
}

fn write_bytecode(program: &Program, destination: &Path) -> Result<()> {
    let content = serde_json::to_string_pretty(&json!({
        "format": "SBTBC",
        "version": 2,
        "program": program
    })).map_err(|error| LangError::plain(error.to_string()))?;
    fs::write(destination, content)
        .map_err(|error| LangError::plain(format!("Cannot write {}: {error}", destination.display())))
}

fn usage() {
    println!("SoftynScript 3.0.0 (Rust)\n\
Usage:\n  ss run <file.ss>            Run a source file\n  ss check <file.ss>          Parse and validate source without running it\n  ss compile <file.ss> [-o file.sbc]\n  ss exec <file.sbc>           Execute compiled SoftynScript bytecode\n  ss new <name>                Create a project with main.ss\n  ss new <name> --library      Create a library in ./libs\n  ss version                  Show runtime version\n  ss help                     Show this help");
}
fn command_main(args: &[String]) -> Result<i32> {
    if args.is_empty() || args[0] == "help" || args[0] == "--help" || args[0] == "-h" {
        usage();
        return Ok(0);
    }
    if args[0] == "version" || args[0] == "--version" {
        println!("SoftynScript native 3.0.0 (Rust)");
        return Ok(0);
    }
    if args[0] == "new" || args[0] == "new_program" {
        if args.len() < 2 {
            return Err(LangError::plain("Usage: ss new <name> [--library]"));
        }
        let name = &args[1];
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err(LangError::plain("Project names may contain only letters, numbers, '-' and '_'"));
        }
        let library = args.iter().any(|arg| arg == "--library" || arg == "-libreria");
        let destination = if library {
            PathBuf::from("libs").join(format!("{name}.ss"))
        } else {
            PathBuf::from(name).join("main.ss")
        };
        if destination.exists() {
            return Err(LangError::plain(format!("File already exists: {}", destination.display())));
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| LangError::plain(format!("Cannot create project folder: {error}")))?;
        }
        let content = if library {
            format!("// {name} library\n\nfn hello() {{\n    console.println(\"Hello from {name}!\");\n}}\n")
        } else {
            format!("fn main() {{\n    console.println(\"Hello from {name}!\");\n}}\n\nmain();\n")
        };
        fs::write(&destination, content)
            .map_err(|error| LangError::plain(format!("Cannot write {}: {error}", destination.display())))?;
        println!("Created: {}", destination.display());
        return Ok(0);
    }

    if args.len() < 2 {
        return Err(LangError::plain(format!("Expected a file after '{}'", args[0])));
    }
    let command = args[0].as_str();
    let file = PathBuf::from(&args[1]);
    if command == "exec" {
        let text = fs::read_to_string(&file)
            .map_err(|error| LangError::plain(format!("Cannot read {}: {error}", file.display())))?;
        let data: JsonValue = serde_json::from_str(&text)
            .map_err(|error| LangError::plain(format!("Invalid bytecode JSON: {error}")))?;
        if data.get("format").and_then(JsonValue::as_str) != Some("SBTBC")
            || data.get("version").and_then(JsonValue::as_u64) != Some(2) {
            return Err(LangError::plain("Unsupported bytecode format. Expected SBTBC version 2."));
        }
        let program: Program = serde_json::from_value(data["program"].clone())
            .map_err(|error| LangError::plain(format!("Invalid bytecode program: {error}")))?;
        let mut engine = Engine::new();
        engine.run(&program)?;
        print!("{}", engine.output);
        io::stdout().flush().ok();
        return Ok(0);
    }

    if !["run", "check", "compile"].contains(&command) {
        return Err(LangError::plain(format!("Unknown command '{command}'. Run 'ss help' for usage.")));
    }
    let source = load_source(&file, &mut Vec::new())?;
    let program = Parser::new(&source)?.parse()?;
    match command {
        "check" => println!("Syntax OK"),
        "compile" => {
            let mut destination = file.with_extension("sbc");
            let mut index = 2usize;
            while index < args.len() {
                if args[index] == "-o" || args[index] == "--output" {
                    index += 1;
                    if index >= args.len() {
                        return Err(LangError::plain("Missing path after -o"));
                    }
                    destination = PathBuf::from(&args[index]);
                } else {
                    return Err(LangError::plain(format!("Unknown compile option '{}'", args[index])));
                }
                index += 1;
            }
            write_bytecode(&program, &destination)?;
            println!("Compiled: {}", destination.display());
        }
        "run" => {
            let mut engine = Engine::new();
            engine.run(&program)?;
            print!("{}", engine.output);
            io::stdout().flush().ok();
        }
        _ => unreachable!(),
    }
    Ok(0)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match command_main(&args) {
        Ok(code) => process::exit(code),
        Err(error) => {
            if error.line > 0 {
                eprintln!("{}:{}: {}", error.line, error.col, error.message);
            } else {
                eprintln!("SoftynScript error: {}", error.message);
            }
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(source: &str) -> String {
        let program = Parser::new(source).unwrap().parse().unwrap();
        let mut engine = Engine::new();
        engine.run(&program).unwrap();
        engine.output
    }

    #[test]
    fn evaluates_typed_variables_and_arithmetic() {
        assert_eq!(run("let int32 count = 2 + 3; console.println(count);"), "5\n");
    }

    #[test]
    fn rejects_missing_semicolon() {
        assert!(Parser::new("let value = 42").unwrap().parse().is_err());
    }

    #[test]
    fn concatenates_strings_and_values() {
        assert_eq!(run("let string name = \"Softyn\"; console.println(\"Hello \" + name);"), "Hello Softyn\n");
    }

    #[test]
    fn supports_functions_and_return_values() {
        let source = "fn add(a int32, b int32) -> int32 { return a + b; } console.println(add(4, 5));";
        assert_eq!(run(source), "9\n");
    }

    #[test]
    fn supports_recursion_and_conditionals() {
        let source = "fn fact(n int32) -> int32 { if n <= 1 { return 1; } return n * fact(n - 1); } console.println(fact(5));";
        assert_eq!(run(source), "120\n");
    }

    #[test]
    fn supports_while_and_assignment() {
        let source = "let int32 n = 0; while n < 4 { n = n + 1; } console.println(n);";
        assert_eq!(run(source), "4\n");
    }

    #[test]
    fn supports_dictionaries_and_methods() {
        let source = "let player = {}; let player.x = 2; player.y = 5; console.println(player.x + player.y);";
        assert_eq!(run(source), "7\n");
    }

    #[test]
    fn supports_classes_and_bound_methods() {
        let source = "class Player { let int32 health = 100; fn damage(amount int32) { this.health = this.health - amount; } } let Player player = Player(); player.damage(15); console.println(player.health);";
        assert_eq!(run(source), "85\n");
    }

    #[test]
    fn supports_enums_and_enum_type_annotations() {
        let source = "enum Direction { NORTH: \"north\", SOUTH } let Direction current = Direction.NORTH; console.println(current);";
        assert_eq!(run(source), "north\n");
    }

    #[test]
    fn supports_dictionary_library_methods() {
        let source = "let dict data = {name: \"Softyn\", count: 3}; console.println(data.get(\"name\")); data.set(\"count\", 4); console.println(data.size());";
        assert_eq!(run(source), "Softyn\n2\n");
    }

    #[test]
    fn supports_string_startswith() {
        assert_eq!(run("let string word = \"SoftynScript\"; console.println(word.startswith(\"Soft\"));"), "True\n");
    }

    #[test]
    fn supports_math_module() {
        assert_eq!(run("use \"math\"; console.println(math.sqrt(81));"), "9.0\n");
    }

    #[test]
    fn validates_integer_ranges() {
        let program = Parser::new("let int8 age = 200;").unwrap().parse().unwrap();
        assert!(Engine::new().run(&program).is_err());
    }

    #[test]
    fn bytecode_round_trip() {
        let program = Parser::new("console.println(\"bytecode\");").unwrap().parse().unwrap();
        let encoded = serde_json::to_string(&program).unwrap();
        let decoded: Program = serde_json::from_str(&encoded).unwrap();
        let mut engine = Engine::new();
        engine.run(&decoded).unwrap();
        assert_eq!(engine.output, "bytecode\n");
    }

    #[test]
    fn language_kit_builds_json_spec() {
        let source = "langkit.create(\"Nova\", \".nv\"); langkit.keyword(\"let\"); console.println(langkit.build());";
        let output = run(source);
        assert!(output.contains("\"SBT-LANGUAGE-SPEC\""));
        assert!(output.contains("\"Nova\""));
    }

    #[test]
    fn reports_unclosed_comments() {
        assert!(Parser::new("/* comment").is_err());
    }
}
