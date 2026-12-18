use keystone_lang::{Direction, Error, Expr, Op, Statement, UnaryOp, parse};

use crate::rhai::{expr_to_rhai, is_rhai_variable_name, parse_rhai, statements_to_rhai};
use crate::text::Message;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CodeLanguage {
    #[default]
    Keystone,
    Rhai,
}

pub(crate) struct ParsedCode {
    pub statements: Vec<Statement>,
    pub has_comments: bool,
}

pub(crate) fn parse_code(code: &str, language: CodeLanguage) -> Result<ParsedCode, Message> {
    match language {
        CodeLanguage::Keystone => parse(code)
            .map(|statements| ParsedCode {
                statements,
                has_comments: false,
            })
            .map_err(|err| format_error(&err)),
        CodeLanguage::Rhai => parse_rhai(code).map(|program| ParsedCode {
            statements: program.statements,
            has_comments: program.has_comments,
        }),
    }
}

pub(crate) fn generate_code(statements: &[Statement], language: CodeLanguage) -> String {
    match language {
        CodeLanguage::Keystone => statements_to_string(statements, 0),
        CodeLanguage::Rhai => statements_to_rhai(statements),
    }
}

pub(crate) fn format_error(err: &Error) -> Message {
    match err {
        Error::NonAsciiOutsideString { line, character } => non_ascii_message(*line, *character),
        Error::SyntaxError { messages } => Message::untranslated(messages.join("\n")),
        other => Message::untranslated(format!("{other:?}")),
    }
}

pub(crate) fn non_ascii_message(line: usize, character: char) -> Message {
    if character == '\u{3000}' {
        Message::new("vpl-non-ascii-space").with("line", line)
    } else {
        Message::new("vpl-non-ascii")
            .with("line", line)
            .with("character", character)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CodeInspection {
    Representable { has_comments: bool },
    Unrepresentable(Message),
}

pub fn inspect_code(code: &str, language: CodeLanguage) -> CodeInspection {
    match parse_code(code, language) {
        Ok(parsed) => CodeInspection::Representable {
            has_comments: parsed.has_comments,
        },
        Err(message) => CodeInspection::Unrepresentable(message),
    }
}

pub trait ToCode {
    fn to_code(&self) -> String;
}

const PREC_UNARY: u8 = 3;
const PREC_ATOM: u8 = 7;

fn op_precedence(op: &Op) -> u8 {
    match op {
        Op::Or => 1,
        Op::And => 2,
        Op::Eq | Op::Neq | Op::Lt | Op::Gt | Op::Le | Op::Ge => 4,
        Op::Add | Op::Sub => 5,
        Op::Mul | Op::Div => 6,
    }
}

fn precedence(expr: &Expr) -> u8 {
    match expr {
        Expr::Binary { op, .. } => op_precedence(op),
        Expr::Unary { .. } => PREC_UNARY,
        _ => PREC_ATOM,
    }
}

fn to_code_with_prec(expr: &Expr, min_prec: u8) -> String {
    let code = expr.to_code();
    if precedence(expr) < min_prec {
        format!("({})", code)
    } else {
        code
    }
}

impl ToCode for Expr {
    fn to_code(&self) -> String {
        match self {
            Expr::Uint(v) => format!("{}", v),
            Expr::Float(v) => format!("{:?}", v),
            Expr::String(s) => format!("\"{}\"", s),
            Expr::Boolean(b) => format!("{}", b),
            Expr::Direction(d) => match d {
                Direction::Left => "left".to_string(),
                Direction::Right => "right".to_string(),
                Direction::Forward => "forward".to_string(),
                Direction::Back => "back".to_string(),
                Direction::Up => "up".to_string(),
                Direction::Down => "down".to_string(),
            },
            Expr::Var(name) => name.clone(),

            Expr::Binary { op, lhs, rhs } => {
                let op_str = match op {
                    Op::Eq => "==",
                    Op::Neq => "!=",
                    Op::Lt => "<",
                    Op::Gt => ">",
                    Op::Le => "<=",
                    Op::Ge => ">=",
                    Op::Add => "+",
                    Op::Sub => "-",
                    Op::Mul => "*",
                    Op::Div => "/",
                    Op::And => "and",
                    Op::Or => "or",
                };
                let prec = op_precedence(op);
                format!(
                    "{} {} {}",
                    to_code_with_prec(lhs, prec),
                    op_str,
                    to_code_with_prec(rhs, prec + 1)
                )
            }

            Expr::Unary { op, exp } => {
                let op_str = match op {
                    UnaryOp::Not => "not",
                };
                format!("{} {}", op_str, to_code_with_prec(exp, PREC_UNARY))
            }

            Expr::Call { callee, args } => {
                let args_str = args
                    .iter()
                    .map(|a| a.to_code())
                    .collect::<Vec<_>>()
                    .join(", ");
                let callee_name = match callee {
                    keystone_lang::Callee::IsTouched => "is_touched",
                    keystone_lang::Callee::IsEmpty => "is_empty",
                    keystone_lang::Callee::Rand => "rand",
                };
                format!("{}({})", callee_name, args_str)
            }
        }
    }
}

pub fn expr_value_problem(expr: &Expr, language: CodeLanguage) -> Option<Message> {
    if language == CodeLanguage::Rhai {
        return rhai_expr_value_problem(expr);
    }
    if let Expr::String(s) = expr
        && s.contains('"')
    {
        return Some(Message::new("vpl-problem-text-quote"));
    }
    let code = format!("print {}", expr.to_code());
    if matches!(parse(&code), Ok(stmts) if stmts == [Statement::Print(expr.clone())]) {
        return None;
    }
    Some(match expr {
        Expr::Var(_) => Message::new("vpl-problem-name"),
        _ => Message::new("vpl-problem-value"),
    })
}

fn rhai_expr_value_problem(expr: &Expr) -> Option<Message> {
    match expr {
        Expr::String(s) if s.contains('"') || s.contains('\\') => {
            Some(Message::new("vpl-problem-text-quote-backslash"))
        }
        Expr::Var(name) => var_name_problem(name, CodeLanguage::Rhai),
        _ => {
            let code = format!("print({});", expr_to_rhai(expr));
            match parse_rhai(&code) {
                Ok(program) if program.statements == [Statement::Print(expr.clone())] => None,
                _ => Some(Message::new("vpl-problem-value")),
            }
        }
    }
}

pub fn var_name_problem(name: &str, language: CodeLanguage) -> Option<Message> {
    if language == CodeLanguage::Rhai {
        return (!is_rhai_variable_name(name)).then(|| Message::new("vpl-problem-name-rhai"));
    }
    let code = format!("{name} = 0");
    match parse(&code) {
        Ok(stmts) if stmts == [Statement::Let(name.to_string(), Expr::Uint(0))] => None,
        _ => Some(Message::new("vpl-problem-name")),
    }
}

pub fn statements_to_string(statements: &[Statement], indent_level: usize) -> String {
    let mut code = String::new();
    let indent = "  ".repeat(indent_level);

    for stmt in statements {
        match stmt {
            Statement::Print(e) => code.push_str(&format!("{}print {}\n", indent, e.to_code())),
            Statement::Move(e) => code.push_str(&format!("{}move {}\n", indent, e.to_code())),
            Statement::Turn(e) => code.push_str(&format!("{}turn {}\n", indent, e.to_code())),
            Statement::Dig(e) => code.push_str(&format!("{}dig {}\n", indent, e.to_code())),
            Statement::Place(e) => code.push_str(&format!("{}place {}\n", indent, e.to_code())),
            Statement::Let(name, e) => {
                code.push_str(&format!("{}{} = {}\n", indent, name, e.to_code()))
            }
            Statement::Sleep(e) => code.push_str(&format!("{}sleep {}\n", indent, e.to_code())),
            Statement::Receive(e) => code.push_str(&format!("{}receive {}\n", indent, e.to_code())),
            Statement::Send(e) => code.push_str(&format!("{}send {}\n", indent, e.to_code())),

            Statement::Loop(cond, body) => {
                code.push_str(&format!("{}loop {}\n", indent, cond.to_code()));
                code.push_str(&statements_to_string(body, indent_level + 1));
                code.push_str(&format!("{}end\n", indent));
            }
            Statement::While(cond, body) => {
                code.push_str(&format!("{}while {}\n", indent, cond.to_code()));
                code.push_str(&statements_to_string(body, indent_level + 1));
                code.push_str(&format!("{}end\n", indent));
            }
            Statement::If(cond, body, else_body) => {
                code.push_str(&format!("{}if {}\n", indent, cond.to_code()));
                code.push_str(&statements_to_string(body, indent_level + 1));
                let mut else_body = else_body.as_deref();
                while let Some(branch) = else_body {
                    if let [Statement::If(cond, body, next)] = branch {
                        code.push_str(&format!("{}else if {}\n", indent, cond.to_code()));
                        code.push_str(&statements_to_string(body, indent_level + 1));
                        else_body = next.as_deref();
                    } else {
                        code.push_str(&format!("{}else\n", indent));
                        code.push_str(&statements_to_string(branch, indent_level + 1));
                        break;
                    }
                }
                code.push_str(&format!("{}end\n", indent));
            }
        }
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use keystone_lang::parse;

    fn bin(op: Op, lhs: Expr, rhs: Expr) -> Expr {
        Expr::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }

    fn not(exp: Expr) -> Expr {
        Expr::Unary {
            op: UnaryOp::Not,
            exp: Box::new(exp),
        }
    }

    fn var(name: &str) -> Expr {
        Expr::Var(name.to_string())
    }

    fn assert_round_trip(expr: Expr, expected: &str) {
        let code = expr.to_code();
        assert_eq!(code, expected);
        let stmts = parse(&format!("print {code}")).unwrap();
        assert_eq!(stmts, vec![Statement::Print(expr)], "code: {code}");
    }

    #[test]
    fn lower_precedence_operand_is_parenthesized() {
        assert_round_trip(
            bin(
                Op::Mul,
                bin(Op::Add, var("x"), Expr::Uint(1)),
                Expr::Uint(2),
            ),
            "(x + 1) * 2",
        );
        assert_round_trip(
            bin(
                Op::Mul,
                Expr::Uint(2),
                bin(Op::Add, var("x"), Expr::Uint(1)),
            ),
            "2 * (x + 1)",
        );
        assert_round_trip(
            bin(Op::And, bin(Op::Or, var("a"), var("b")), var("c")),
            "(a or b) and c",
        );
    }

    #[test]
    fn higher_precedence_operand_is_not_parenthesized() {
        assert_round_trip(
            bin(
                Op::Add,
                var("x"),
                bin(Op::Mul, Expr::Uint(1), Expr::Uint(2)),
            ),
            "x + 1 * 2",
        );
        assert_round_trip(
            bin(
                Op::Or,
                bin(Op::And, not(var("a")), var("b")),
                bin(Op::Lt, var("x"), Expr::Uint(3)),
            ),
            "not a and b or x < 3",
        );
    }

    #[test]
    fn left_associativity_is_preserved() {
        assert_round_trip(
            bin(
                Op::Sub,
                bin(Op::Sub, var("x"), Expr::Uint(1)),
                Expr::Uint(2),
            ),
            "x - 1 - 2",
        );
        assert_round_trip(
            bin(
                Op::Sub,
                var("x"),
                bin(Op::Sub, Expr::Uint(1), Expr::Uint(2)),
            ),
            "x - (1 - 2)",
        );
        assert_round_trip(
            bin(
                Op::Div,
                var("x"),
                bin(Op::Mul, Expr::Uint(2), Expr::Uint(3)),
            ),
            "x / (2 * 3)",
        );
        assert_round_trip(
            bin(Op::Eq, var("a"), bin(Op::Eq, var("b"), var("c"))),
            "a == (b == c)",
        );
    }

    #[test]
    fn not_operand_and_not_as_operand() {
        assert_round_trip(not(bin(Op::And, var("a"), var("b"))), "not (a and b)");
        assert_round_trip(not(bin(Op::Eq, var("x"), Expr::Uint(1))), "not x == 1");
        assert_round_trip(not(not(var("a"))), "not not a");
        assert_round_trip(bin(Op::Eq, not(var("a")), var("b")), "(not a) == b");
        assert_round_trip(bin(Op::Eq, var("b"), not(var("a"))), "b == (not a)");
    }

    #[test]
    fn call_arguments_are_not_parenthesized() {
        assert_round_trip(
            bin(
                Op::Mul,
                Expr::Call {
                    callee: keystone_lang::Callee::Rand,
                    args: vec![
                        Box::new(bin(Op::Add, var("x"), Expr::Uint(1))),
                        Box::new(Expr::Uint(10)),
                    ],
                },
                Expr::Uint(2),
            ),
            "rand(x + 1, 10) * 2",
        );
    }

    #[test]
    fn detects_values_that_cannot_be_written() {
        assert!(
            expr_value_problem(
                &Expr::String("hello \"world\"".to_string()),
                CodeLanguage::Keystone
            )
            .is_some()
        );
        assert!(
            expr_value_problem(
                &Expr::String("hello world".to_string()),
                CodeLanguage::Keystone
            )
            .is_none()
        );
        assert!(expr_value_problem(&var("my_x1"), CodeLanguage::Keystone).is_none());
        assert!(expr_value_problem(&var(""), CodeLanguage::Keystone).is_some());
        assert!(expr_value_problem(&var("my x"), CodeLanguage::Keystone).is_some());
        assert!(expr_value_problem(&var("1x"), CodeLanguage::Keystone).is_some());
        assert!(expr_value_problem(&var("forward"), CodeLanguage::Keystone).is_some());
        assert!(expr_value_problem(&var("if"), CodeLanguage::Keystone).is_some());
        assert!(expr_value_problem(&Expr::Float(1.5), CodeLanguage::Keystone).is_none());
        assert!(expr_value_problem(&Expr::Float(-1.5), CodeLanguage::Keystone).is_some());

        assert!(var_name_problem("x", CodeLanguage::Keystone).is_none());
        assert!(var_name_problem("my x", CodeLanguage::Keystone).is_some());
        assert!(var_name_problem("", CodeLanguage::Keystone).is_some());
    }

    #[test]
    fn text_parentheses_survive_reload() {
        let stmts = parse("x = (x + 1) * 2\nif not (a or b)\n  move forward\nend").unwrap();
        let code = statements_to_string(&stmts, 0);
        assert_eq!(
            code,
            "x = (x + 1) * 2\nif not (a or b)\n  move forward\nend\n"
        );
    }
}
