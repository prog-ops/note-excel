// Mine: spreadsheet formulas.
// `+` adds numbers. When either side is text, `+` joins the words with a space,
// so "hello" + "world" becomes "hello world". Comparisons return TRUE or FALSE.

use crate::addr::CellAddr;
use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Empty,
    Number(f64),
    Text(String),
    Bool(bool),
    Error(EvalError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvalError {
    Parse,
    Ref,
    Div0,
    Value,
    Cycle,
    Name,
}

impl EvalError {
    pub fn label(self) -> &'static str {
        match self {
            Self::Parse => "#PARSE!",
            Self::Ref => "#REF!",
            Self::Div0 => "#DIV/0!",
            Self::Value => "#VALUE!",
            Self::Cycle => "#CYCLE!",
            Self::Name => "#NAME!",
        }
    }
}

impl Value {
    pub fn display(&self) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Number(number) => format_number(*number),
            Self::Text(text) => text.clone(),
            Self::Bool(true) => "TRUE".to_string(),
            Self::Bool(false) => "FALSE".to_string(),
            Self::Error(error) => error.label().to_string(),
        }
    }
}

pub fn format_number(number: f64) -> String {
    if !number.is_finite() {
        return EvalError::Value.label().to_string();
    }
    if number == 0.0 {
        return "0".to_string();
    }
    let rounded = (number * 1e10).round() / 1e10;
    if (rounded - rounded.round()).abs() < 1e-9 && rounded.abs() < 1e15 {
        return format!("{}", rounded.round() as i64);
    }
    let mut text = format!("{rounded:.10}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    text
}

/// Join two pieces the way note text should read. A missing space is inserted.
/// A space the user already typed is kept, without doubling it.
pub fn join_text(left: &str, right: &str) -> String {
    if left.is_empty() {
        return right.to_string();
    }
    if right.is_empty() {
        return left.to_string();
    }
    let left_breaks = left.chars().last().is_some_and(char::is_whitespace);
    let right_breaks = right.chars().next().is_some_and(char::is_whitespace);
    if left_breaks || right_breaks {
        format!("{left}{right}")
    } else {
        format!("{left} {right}")
    }
}

pub fn compare_order(left: &Value, right: &Value) -> Result<Ordering, EvalError> {
    if let Some(error) = error_of(left).or_else(|| error_of(right)) {
        return Err(error);
    }
    if let (Some(left_number), Some(right_number)) = (numeric_kind(left), numeric_kind(right)) {
        return Ok(left_number.total_cmp(&right_number));
    }
    Ok(left.display().cmp(&right.display()))
}

pub fn compare_sentence(left_name: &str, left: &Value, right_name: &str, right: &Value) -> String {
    if matches!((left, right), (Value::Empty, Value::Empty)) {
        return format!("{left_name} and {right_name} are both empty");
    }
    match compare_order(left, right) {
        Err(error) => format!(
            "{left_name} and {right_name} cannot be compared · {}",
            error.label()
        ),
        Ok(Ordering::Equal) => {
            format!("{left_name} and {right_name} are equal · {}", shown(left))
        }
        Ok(Ordering::Less) => format!(
            "{left_name} is less than {right_name} · {} < {}",
            shown(left),
            shown(right)
        ),
        Ok(Ordering::Greater) => format!(
            "{left_name} is greater than {right_name} · {} > {}",
            shown(left),
            shown(right)
        ),
    }
}

fn shown(value: &Value) -> String {
    match value {
        Value::Text(text) => format!("\"{text}\""),
        Value::Empty => "(empty)".to_string(),
        other => other.display(),
    }
}

pub trait CellSource {
    fn cell(&mut self, addr: CellAddr) -> Value;
}

pub fn interpret(raw: &str, source: &mut dyn CellSource) -> Value {
    if raw.is_empty() {
        return Value::Empty;
    }
    // Mine: a leading apostrophe stores the rest as text, even when it starts with = or a digit.
    if let Some(text) = raw.strip_prefix('\'') {
        return Value::Text(text.to_string());
    }
    if let Some(formula) = raw.strip_prefix('=') {
        return match parse(formula) {
            Ok(expr) => eval(&expr, source),
            Err(()) => Value::Error(EvalError::Parse),
        };
    }
    if let Some(number) = parse_user_number(raw) {
        return Value::Number(number);
    }
    Value::Text(raw.to_string())
}

pub fn parse_user_number(raw: &str) -> Option<f64> {
    let text = raw.trim();
    if !is_plain_number(text) {
        return None;
    }
    let number: f64 = text.parse().ok()?;
    number.is_finite().then_some(number)
}

fn is_plain_number(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let mut index = 0;
    if bytes[0] == b'+' || bytes[0] == b'-' {
        index += 1;
    }
    let mut saw_digit = false;
    let mut saw_dot = false;
    while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'.') {
        if bytes[index] == b'.' {
            if saw_dot {
                return false;
            }
            saw_dot = true;
        } else {
            saw_digit = true;
        }
        index += 1;
    }
    if !saw_digit {
        return false;
    }
    if index < bytes.len() && (bytes[index] == b'e' || bytes[index] == b'E') {
        index += 1;
        if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
            index += 1;
        }
        let exponent = index;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
        if index == exponent {
            return false;
        }
    }
    index == bytes.len()
}

#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Literal(Value),
    Ref(CellAddr),
    Neg(Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Call(String, Vec<Arg>),
}

#[derive(Clone, Debug, PartialEq)]
enum Arg {
    Expr(Expr),
    Range(CellAddr, CellAddr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Concat,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

fn parse(input: &str) -> Result<Expr, ()> {
    let mut parser = Parser { input, index: 0 };
    let expr = parser.parse_comparison()?;
    parser.skip();
    if parser.index != parser.input.len() {
        return Err(());
    }
    Ok(expr)
}

struct Parser<'a> {
    input: &'a str,
    index: usize,
}

impl<'a> Parser<'a> {
    fn skip(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.index += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<char> {
        self.input[self.index..].chars().next()
    }

    fn eat(&mut self, token: &str) -> bool {
        self.skip();
        if self.input[self.index..].starts_with(token) {
            self.index += token.len();
            true
        } else {
            false
        }
    }

    fn parse_comparison(&mut self) -> Result<Expr, ()> {
        let mut left = self.parse_additive()?;
        loop {
            let op = if self.eat("<>") || self.eat("!=") {
                BinOp::Ne
            } else if self.eat("<=") {
                BinOp::Le
            } else if self.eat(">=") {
                BinOp::Ge
            } else if self.eat("==") || self.eat("=") {
                BinOp::Eq
            } else if self.eat("<") {
                BinOp::Lt
            } else if self.eat(">") {
                BinOp::Gt
            } else {
                break;
            };
            let right = self.parse_additive()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr, ()> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = if self.eat("+") {
                BinOp::Add
            } else if self.eat("-") {
                BinOp::Sub
            } else if self.eat("&") {
                BinOp::Concat
            } else {
                break;
            };
            let right = self.parse_multiplicative()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, ()> {
        let mut left = self.parse_factor()?;
        loop {
            let op = if self.eat("*") {
                BinOp::Mul
            } else if self.eat("/") {
                BinOp::Div
            } else {
                break;
            };
            let right = self.parse_factor()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_factor(&mut self) -> Result<Expr, ()> {
        self.skip();
        if self.eat("+") {
            return self.parse_factor();
        }
        if self.eat("-") {
            let inner = self.parse_factor()?;
            return Ok(Expr::Neg(Box::new(inner)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, ()> {
        self.skip();
        if self.eat("(") {
            let inner = self.parse_comparison()?;
            if !self.eat(")") {
                return Err(());
            }
            return Ok(inner);
        }
        if self.peek() == Some('"') {
            return Ok(Expr::Literal(Value::Text(self.parse_string()?)));
        }
        if self
            .peek()
            .is_some_and(|ch| ch.is_ascii_digit() || ch == '.')
        {
            return Ok(Expr::Literal(Value::Number(self.parse_number()?)));
        }
        if self.peek().is_some_and(|ch| ch.is_ascii_alphabetic()) {
            let ident = self.parse_ident()?;
            self.skip();
            if self.peek() == Some('(') {
                return Ok(Expr::Call(ident, self.parse_args()?));
            }
            return ident_expr(ident);
        }
        Err(())
    }

    fn parse_args(&mut self) -> Result<Vec<Arg>, ()> {
        if !self.eat("(") {
            return Err(());
        }
        let mut args = Vec::new();
        self.skip();
        if self.eat(")") {
            return Ok(args);
        }
        loop {
            args.push(self.parse_arg()?);
            self.skip();
            if self.eat(",") {
                continue;
            }
            if self.eat(")") {
                break;
            }
            return Err(());
        }
        Ok(args)
    }

    fn parse_arg(&mut self) -> Result<Arg, ()> {
        let checkpoint = self.index;
        self.skip();
        if self.peek().is_some_and(|ch| ch.is_ascii_alphabetic()) {
            let ident = self.parse_ident()?;
            if self.eat(":") {
                let Some(start) = CellAddr::parse(&ident) else {
                    return Err(());
                };
                let end = CellAddr::parse(&self.parse_ident()?).ok_or(())?;
                return Ok(Arg::Range(start, end));
            }
        }
        self.index = checkpoint;
        Ok(Arg::Expr(self.parse_comparison()?))
    }

    fn parse_string(&mut self) -> Result<String, ()> {
        if !self.eat("\"") {
            return Err(());
        }
        let mut text = String::new();
        loop {
            let Some(ch) = self.peek() else {
                return Err(());
            };
            self.index += ch.len_utf8();
            if ch == '"' {
                if self.peek() == Some('"') {
                    self.index += 1;
                    text.push('"');
                } else {
                    break;
                }
            } else {
                text.push(ch);
            }
        }
        Ok(text)
    }

    fn parse_number(&mut self) -> Result<f64, ()> {
        self.skip();
        let start = self.index;
        let bytes = self.input.as_bytes();
        if self.index < bytes.len() && bytes[self.index] == b'.' {
            self.index += 1;
        }
        while self.index < bytes.len() && bytes[self.index].is_ascii_digit() {
            self.index += 1;
        }
        if self.index < bytes.len()
            && bytes[self.index] == b'.'
            && !self.input[start..self.index].contains('.')
        {
            self.index += 1;
            while self.index < bytes.len() && bytes[self.index].is_ascii_digit() {
                self.index += 1;
            }
        }
        if self.index < bytes.len() && (bytes[self.index] == b'e' || bytes[self.index] == b'E') {
            let exponent = self.index;
            self.index += 1;
            if self.index < bytes.len() && (bytes[self.index] == b'+' || bytes[self.index] == b'-')
            {
                self.index += 1;
            }
            let digits = self.index;
            while self.index < bytes.len() && bytes[self.index].is_ascii_digit() {
                self.index += 1;
            }
            if self.index == digits {
                self.index = exponent;
            }
        }
        if self.index == start
            || !self.input[start..self.index]
                .bytes()
                .any(|byte| byte.is_ascii_digit())
        {
            return Err(());
        }
        self.input[start..self.index].parse().map_err(|_| ())
    }

    fn parse_ident(&mut self) -> Result<String, ()> {
        self.skip();
        let start = self.index;
        let Some(first) = self.peek() else {
            return Err(());
        };
        if !first.is_ascii_alphabetic() {
            return Err(());
        }
        self.index += first.len_utf8();
        while let Some(ch) = self.peek() {
            if ch.is_ascii_alphanumeric() {
                self.index += ch.len_utf8();
            } else {
                break;
            }
        }
        Ok(self.input[start..self.index].to_string())
    }
}

fn ident_expr(ident: String) -> Result<Expr, ()> {
    match ident.to_ascii_uppercase().as_str() {
        "TRUE" => Ok(Expr::Literal(Value::Bool(true))),
        "FALSE" => Ok(Expr::Literal(Value::Bool(false))),
        _ => {
            let addr = CellAddr::parse(&ident).ok_or(())?;
            Ok(Expr::Ref(addr))
        }
    }
}

fn eval(expr: &Expr, source: &mut dyn CellSource) -> Value {
    match expr {
        Expr::Literal(value) => value.clone(),
        Expr::Ref(addr) => source.cell(*addr),
        Expr::Neg(inner) => match eval(inner, source) {
            Value::Error(error) => Value::Error(error),
            other => match as_number(&other) {
                Some(number) => Value::Number(-number),
                None => Value::Error(EvalError::Value),
            },
        },
        Expr::Binary(op, left, right) => {
            let left = eval(left, source);
            let right = eval(right, source);
            eval_binary(*op, left, right)
        }
        Expr::Call(name, args) => eval_call(name, args, source),
    }
}

fn eval_binary(op: BinOp, left: Value, right: Value) -> Value {
    if matches!(
        op,
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge
    ) {
        return eval_compare(op, left, right);
    }
    if let Some(error) = error_of(&left).or_else(|| error_of(&right)) {
        return Value::Error(error);
    }
    match op {
        BinOp::Add => add_values(left, right),
        BinOp::Concat => Value::Text(format!("{}{}", left.display(), right.display())),
        BinOp::Sub => arith(left, right, |a, b| Some(a - b)),
        BinOp::Mul => arith(left, right, |a, b| Some(a * b)),
        BinOp::Div => arith(
            left,
            right,
            |a, b| if b == 0.0 { None } else { Some(a / b) },
        ),
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => unreachable!(),
    }
}

fn add_values(left: Value, right: Value) -> Value {
    if matches!(left, Value::Text(_)) || matches!(right, Value::Text(_)) {
        return Value::Text(join_text(&left.display(), &right.display()));
    }
    match (as_number(&left), as_number(&right)) {
        (Some(left_number), Some(right_number)) => Value::Number(left_number + right_number),
        _ => Value::Text(join_text(&left.display(), &right.display())),
    }
}

fn arith(left: Value, right: Value, op: impl Fn(f64, f64) -> Option<f64>) -> Value {
    match (as_number(&left), as_number(&right)) {
        (Some(left_number), Some(right_number)) => match op(left_number, right_number) {
            Some(number) => Value::Number(number),
            None => Value::Error(EvalError::Div0),
        },
        _ => Value::Error(EvalError::Value),
    }
}

fn eval_compare(op: BinOp, left: Value, right: Value) -> Value {
    match compare_order(&left, &right) {
        Err(error) => Value::Error(error),
        Ok(order) => Value::Bool(match op {
            BinOp::Eq => order.is_eq(),
            BinOp::Ne => order.is_ne(),
            BinOp::Lt => order.is_lt(),
            BinOp::Gt => order.is_gt(),
            BinOp::Le => order.is_le(),
            BinOp::Ge => order.is_ge(),
            _ => false,
        }),
    }
}

fn eval_call(name: &str, args: &[Arg], source: &mut dyn CellSource) -> Value {
    let mut values = Vec::new();
    for arg in args {
        match arg {
            Arg::Expr(expr) => values.push(eval(expr, source)),
            Arg::Range(start, end) => {
                let col0 = start.col.min(end.col);
                let col1 = start.col.max(end.col);
                let row0 = start.row.min(end.row);
                let row1 = start.row.max(end.row);
                for row in row0..=row1 {
                    for col in col0..=col1 {
                        values.push(source.cell(CellAddr::new(col, row)));
                    }
                }
            }
        }
    }

    match name.to_ascii_uppercase().as_str() {
        "SUM" => reduce_numbers(&values, 0.0, |total, number| total + number, true),
        "AVERAGE" | "AVG" => average(&values),
        "MIN" => extreme(&values, true),
        "MAX" => extreme(&values, false),
        "CONCAT" => concat_values(&values),
        "COUNT" => count_numbers(&values),
        "COUNTA" => count_present(&values),
        _ => Value::Error(EvalError::Name),
    }
}

fn reduce_numbers(
    values: &[Value],
    seed: f64,
    fold: impl Fn(f64, f64) -> f64,
    empty_is_seed: bool,
) -> Value {
    let mut total = seed;
    let mut saw = false;
    for value in values {
        if let Some(error) = error_of(value) {
            return Value::Error(error);
        }
        match numeric_for_agg(value) {
            Agg::Skip => {}
            Agg::Number(number) => {
                total = fold(total, number);
                saw = true;
            }
        }
    }
    if saw || empty_is_seed {
        Value::Number(total)
    } else {
        Value::Error(EvalError::Value)
    }
}

fn average(values: &[Value]) -> Value {
    let mut total = 0.0;
    let mut count = 0.0;
    for value in values {
        if let Some(error) = error_of(value) {
            return Value::Error(error);
        }
        if let Agg::Number(number) = numeric_for_agg(value) {
            total += number;
            count += 1.0;
        }
    }
    if count == 0.0 {
        Value::Error(EvalError::Div0)
    } else {
        Value::Number(total / count)
    }
}

fn extreme(values: &[Value], want_min: bool) -> Value {
    let mut best: Option<f64> = None;
    for value in values {
        if let Some(error) = error_of(value) {
            return Value::Error(error);
        }
        if let Agg::Number(number) = numeric_for_agg(value) {
            best = Some(match best {
                Some(current) if want_min => current.min(number),
                Some(current) => current.max(number),
                None => number,
            });
        }
    }
    best.map(Value::Number)
        .unwrap_or(Value::Error(EvalError::Value))
}

fn concat_values(values: &[Value]) -> Value {
    let mut text = String::new();
    let mut started = false;
    for value in values {
        if let Some(error) = error_of(value) {
            return Value::Error(error);
        }
        if matches!(value, Value::Empty) || value.display().is_empty() {
            continue;
        }
        if started {
            text = join_text(&text, &value.display());
        } else {
            text = value.display();
            started = true;
        }
    }
    if started {
        Value::Text(text)
    } else {
        Value::Empty
    }
}

fn count_numbers(values: &[Value]) -> Value {
    let mut count = 0.0;
    for value in values {
        if let Some(error) = error_of(value) {
            return Value::Error(error);
        }
        if matches!(numeric_for_agg(value), Agg::Number(_)) {
            count += 1.0;
        }
    }
    Value::Number(count)
}

fn count_present(values: &[Value]) -> Value {
    let mut count = 0.0;
    for value in values {
        if let Some(error) = error_of(value) {
            return Value::Error(error);
        }
        if !matches!(value, Value::Empty) {
            count += 1.0;
        }
    }
    Value::Number(count)
}

enum Agg {
    Skip,
    Number(f64),
}

/// SUM and its siblings use numbers and numeric text. Words are skipped.
fn numeric_for_agg(value: &Value) -> Agg {
    match value {
        Value::Empty => Agg::Skip,
        Value::Number(number) if number.is_finite() => Agg::Number(*number),
        Value::Bool(true) => Agg::Number(1.0),
        Value::Bool(false) => Agg::Number(0.0),
        Value::Text(text) => parse_user_number(text)
            .map(Agg::Number)
            .unwrap_or(Agg::Skip),
        _ => Agg::Skip,
    }
}

fn as_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) if number.is_finite() => Some(*number),
        Value::Empty => Some(0.0),
        Value::Bool(true) => Some(1.0),
        Value::Bool(false) => Some(0.0),
        Value::Text(text) => parse_user_number(text),
        _ => None,
    }
}

/// Numbers, booleans, and empty cells compare numerically.
/// Plain words stay words, so "hello" and "world" compare as text.
fn numeric_kind(value: &Value) -> Option<f64> {
    match value {
        Value::Text(text) => parse_user_number(text),
        other => as_number(other),
    }
}

fn error_of(value: &Value) -> Option<EvalError> {
    match value {
        Value::Error(error) => Some(*error),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct MapSource {
        cells: HashMap<CellAddr, Value>,
    }

    impl CellSource for MapSource {
        fn cell(&mut self, addr: CellAddr) -> Value {
            self.cells.get(&addr).cloned().unwrap_or(Value::Empty)
        }
    }

    fn source(pairs: &[(&str, Value)]) -> MapSource {
        MapSource {
            cells: pairs
                .iter()
                .map(|(label, value)| (CellAddr::parse(label).unwrap(), value.clone()))
                .collect(),
        }
    }

    fn eval_raw(raw: &str, pairs: &[(&str, Value)]) -> Value {
        let mut cells = source(pairs);
        interpret(raw, &mut cells)
    }

    #[test]
    fn hello_plus_world_joins_with_a_space() {
        let value = eval_raw(
            "=A1+B1",
            &[
                ("A1", Value::Text("hello".into())),
                ("B1", Value::Text("world".into())),
            ],
        );
        assert_eq!(value.display(), "hello world");
    }

    #[test]
    fn explicit_space_is_not_doubled() {
        let value = eval_raw("=\"hello\"+\" \"+\"world\"", &[]);
        assert_eq!(value.display(), "hello world");
    }

    #[test]
    fn three_words_and_tight_concat() {
        let value = eval_raw(
            "=A1+B1+C1",
            &[
                ("A1", Value::Text("hello".into())),
                ("B1", Value::Text("world".into())),
                ("C1", Value::Text("today".into())),
            ],
        );
        assert_eq!(value.display(), "hello world today");
        assert_eq!(
            eval_raw(
                "=A1&B1",
                &[
                    ("A1", Value::Text("hello".into())),
                    ("B1", Value::Text("world".into()))
                ]
            )
            .display(),
            "helloworld"
        );
    }

    #[test]
    fn numbers_still_calculate() {
        assert_eq!(
            eval_raw(
                "=A1+B1",
                &[("A1", Value::Number(2.0)), ("B1", Value::Number(3.0))]
            )
            .display(),
            "5"
        );
        assert_eq!(eval_raw("=2+3*4", &[]).display(), "14");
        assert_eq!(eval_raw("=(2+3)*4", &[]).display(), "20");
        assert_eq!(eval_raw("=10-3", &[]).display(), "7");
        assert_eq!(eval_raw("=-5+2", &[]).display(), "-3");
        assert_eq!(eval_raw("=8/2", &[]).display(), "4");
        assert_eq!(eval_raw("=1/0", &[]), Value::Error(EvalError::Div0));
        assert_eq!(eval_raw("=\"hello\"-1", &[]), Value::Error(EvalError::Value));
    }

    #[test]
    fn text_plus_number_reads_as_a_note() {
        let value = eval_raw(
            "=A1+B1",
            &[
                ("A1", Value::Text("item".into())),
                ("B1", Value::Number(12.0)),
            ],
        );
        assert_eq!(value.display(), "item 12");
    }

    #[test]
    fn cells_can_be_compared() {
        let words = [
            ("A1", Value::Text("hello".into())),
            ("B1", Value::Text("world".into())),
        ];
        assert_eq!(eval_raw("=A1=B1", &words).display(), "FALSE");
        assert_eq!(eval_raw("=A1<>B1", &words).display(), "TRUE");
        assert_eq!(eval_raw("=A1<B1", &words).display(), "TRUE");
        assert_eq!(
            eval_raw(
                "=A2>B2",
                &[("A2", Value::Number(10.0)), ("B2", Value::Number(4.0))]
            )
            .display(),
            "TRUE"
        );
        assert_eq!(
            compare_sentence(
                "A1",
                &Value::Text("hello".into()),
                "B1",
                &Value::Text("world".into())
            ),
            "A1 is less than B1 · \"hello\" < \"world\""
        );
    }

    #[test]
    fn aggregates_and_errors() {
        let cells = [
            ("A1", Value::Text("hello".into())),
            ("B1", Value::Text("world".into())),
            ("A2", Value::Number(10.0)),
            ("B2", Value::Number(4.0)),
        ];
        assert_eq!(eval_raw("=SUM(A2:B2)", &cells).display(), "14");
        assert_eq!(eval_raw("=AVERAGE(A2,B2)", &cells).display(), "7");
        assert_eq!(eval_raw("=MIN(A2:B2)", &cells).display(), "4");
        assert_eq!(eval_raw("=MAX(A2:B2)", &cells).display(), "10");
        assert_eq!(eval_raw("=CONCAT(A1,B1)", &cells).display(), "hello world");
        assert_eq!(eval_raw("=COUNT(A1:B2)", &cells).display(), "2");
        assert_eq!(eval_raw("=COUNTA(A1:B2)", &cells).display(), "4");
        assert_eq!(
            eval_raw("=NOSUCH(A1)", &cells),
            Value::Error(EvalError::Name)
        );
        assert_eq!(eval_raw("=A1+", &cells), Value::Error(EvalError::Parse));
        assert_eq!(eval_raw("=1.2.3", &[]), Value::Error(EvalError::Parse));
    }

    #[test]
    fn literals_and_forced_text() {
        assert_eq!(
            interpret("hello", &mut source(&[])),
            Value::Text("hello".into())
        );
        assert_eq!(interpret(" 10 ", &mut source(&[])), Value::Number(10.0));
        assert_eq!(interpret("'5", &mut source(&[])), Value::Text("5".into()));
        assert_eq!(
            interpret("'=A1", &mut source(&[])),
            Value::Text("=A1".into())
        );
        assert_eq!(interpret("", &mut source(&[])), Value::Empty);
        assert_eq!(format_number(0.1 + 0.2), "0.3");
    }
}
