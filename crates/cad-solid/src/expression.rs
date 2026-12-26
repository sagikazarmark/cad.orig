use super::*;
use std::fmt::Write;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Mm,
    Deg,
    Scalar,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Operator {
    Add,
    Sub,
    Mul,
    Div,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Expr {
    Literal {
        value: f64,
        unit: Unit,
    },
    Ref {
        id: String,
    },
    Binary {
        operator: Operator,
        left: Box<Expr>,
        right: Box<Expr>,
    },
}
pub(super) type Values = BTreeMap<String, (Unit, f64)>;

impl Expr {
    pub(super) fn inspect(
        &self,
        refs: &mut BTreeSet<String>,
        depth: u8,
        work: &mut usize,
    ) -> Result<(), &'static str> {
        *work += 1;
        if depth > 16 || *work > 1024 {
            return Err("reduce depth to 16 and total nodes to 1024");
        }
        match self {
            Self::Ref { id } => {
                refs.insert(id.clone());
            }
            Self::Binary { left, right, .. } => {
                left.inspect(refs, depth + 1, work)?;
                right.inspect(refs, depth + 1, work)?;
            }
            Self::Literal { .. } => (),
        }
        Ok(())
    }
    pub(super) fn eval(&self, values: &Values, path: &str, id: &str) -> Check<(Unit, f64)> {
        use Operator::*;
        use Unit::Scalar;
        let (unit, n) = match self {
            Self::Literal { unit, value } => (*unit, *value),
            Self::Ref { id: source } => *values.get(source).ok_or_else(|| {
                issue(
                    "param.missing",
                    path,
                    id,
                    source,
                    "restore the referenced parameter",
                )
            })?,
            Self::Binary {
                operator,
                left,
                right,
            } => {
                let (u, a) = left.eval(values, &format!("{path}/binary/left"), id)?;
                let (v, b) = right.eval(values, &format!("{path}/binary/right"), id)?;
                match operator {
                    Add if u == v => (u, a + b),
                    Sub if u == v => (u, a - b),
                    Mul if u == Scalar => (v, a * b),
                    Mul if v == Scalar => (u, a * b),
                    Div if b == 0. => {
                        return Err(issue("param.zero", path, id, b, "use a nonzero divisor"));
                    }
                    Div if v == Scalar => (u, a / b),
                    Div if u == v => (Scalar, a / b),
                    _ => {
                        return Err(issue(
                            "param.units",
                            path,
                            id,
                            format!("{u:?} {operator:?} {v:?}"),
                            "add like units, scale by a scalar or divide like units",
                        ));
                    }
                }
            }
        };
        if !n.is_finite() || n.abs() > 10000. {
            return Err(issue(
                "param.range",
                path,
                id,
                n,
                "keep each finite intermediate within ±10000",
            ));
        }
        Ok((unit, if n == 0. { 0. } else { n }))
    }
}

struct Parser<'a> {
    rest: &'a str,
    doc: &'a Document,
    nodes: u16,
}
impl Parser<'_> {
    fn eat(&mut self, c: char) -> bool {
        self.rest = self.rest.trim_start();
        if let Some(r) = self.rest.strip_prefix(c) {
            self.rest = r;
            true
        } else {
            false
        }
    }
    fn parse(&mut self, min: u8, depth: u8) -> Option<Expr> {
        if depth > 32 || self.nodes >= 3072 {
            return None;
        }
        self.nodes += 1;
        let mut lhs = if self.eat('(') {
            let e = self.parse(0, depth + 1)?;
            self.eat(')').then_some(e)?
        } else if self.eat('-') {
            let operand = self.parse(3, depth + 1)?;
            if let Expr::Literal { unit, value } = operand {
                Expr::Literal {
                    unit,
                    value: -value,
                }
            } else {
                Expr::Binary {
                    operator: Operator::Mul,
                    left: Box::new(Expr::Literal {
                        value: -1.,
                        unit: Unit::Scalar,
                    }),
                    right: Box::new(operand),
                }
            }
        } else if self
            .rest
            .starts_with(|c: char| c.is_ascii_digit() || c == '.')
        {
            let mut end = 0;
            for (i, c) in self.rest.char_indices() {
                if !(c.is_ascii_digit()
                    || matches!(c, '.' | 'e' | 'E')
                    || (matches!(c, '+' | '-') && self.rest[..i].ends_with(['e', 'E'])))
                {
                    break;
                }
                end = i + 1;
            }
            let value = self.rest[..end]
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())?;
            self.rest = self.rest[end..].trim_start();
            let unit = if let Some(r) = self.rest.strip_prefix("mm") {
                self.rest = r;
                Unit::Mm
            } else if let Some(r) = self.rest.strip_prefix("deg") {
                self.rest = r;
                Unit::Deg
            } else {
                Unit::Scalar
            };
            Expr::Literal { unit, value }
        } else {
            let end = self
                .rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(self.rest.len());
            let name = &self.rest[..end];
            self.rest = &self.rest[end..];
            let mut matches = self.doc.parameters.iter().filter(|p| p.symbol == name);
            let id = matches.next()?.id.clone();
            if matches.next().is_some() {
                return None;
            }
            Expr::Ref { id }
        };
        let mut chain = 0;
        loop {
            self.rest = self.rest.trim_start();
            let (prec, operator) = match self.rest.as_bytes().first() {
                Some(b'+') => (1, Operator::Add),
                Some(b'-') => (1, Operator::Sub),
                Some(b'*') => (2, Operator::Mul),
                Some(b'/') => (2, Operator::Div),
                _ => break,
            };
            if prec < min {
                break;
            }
            chain += 1;
            if chain > 15 {
                return None;
            }
            self.rest = &self.rest[1..];
            lhs = Expr::Binary {
                operator,
                left: Box::new(lhs),
                right: Box::new(self.parse(prec + 1, depth + 1)?),
            };
        }
        Some(lhs)
    }
}
impl Document {
    pub fn evaluate_expression(&self, expr: &Expr) -> Check<(Unit, f64)> {
        expr.inspect(&mut BTreeSet::new(), 1, &mut 0)
            .map_err(|why| issue("budget.expression", "/expr", "input", "excessive work", why))?;
        expr.eval(&self.compile()?.values, "/expr", "input")
    }
    pub fn parse_expression(&self, text: &str) -> Check<Expr> {
        let mut p = Parser {
            rest: text,
            doc: self,
            nodes: 0,
        };
        if text.len() <= 32768
            && let Some(expr) = p.parse(0, 0)
            && p.rest.is_empty()
            && expr.inspect(&mut BTreeSet::new(), 1, &mut 0).is_ok()
        {
            return Ok(expr);
        }
        Err(issue(
            "expr.syntax",
            "/expr",
            "input",
            format!("invalid expression at byte {}", text.len() - p.rest.len()),
            "use unique symbols, numbers, mm, deg, parentheses and + - * /; simplify deep expressions",
        ))
    }
    pub fn display_expression(&self, expr: &Expr) -> Check<String> {
        let mut s = String::new();
        match expr {
            Expr::Literal { value, unit } => write!(
                s,
                "{value:?}{}",
                match unit {
                    Unit::Mm => "mm",
                    Unit::Deg => "deg",
                    Unit::Scalar => "",
                }
            )
            .unwrap(),
            Expr::Ref { id } => s.push_str(
                &self
                    .parameters
                    .iter()
                    .find(|p| &p.id == id)
                    .ok_or_else(|| {
                        issue(
                            "param.missing",
                            "/expr",
                            "symbol",
                            id,
                            "restore the parameter",
                        )
                    })?
                    .symbol,
            ),
            Expr::Binary {
                operator,
                left,
                right,
            } => write!(
                s,
                "({} {} {})",
                self.display_expression(left)?,
                match operator {
                    Operator::Add => "+",
                    Operator::Sub => "-",
                    Operator::Mul => "*",
                    Operator::Div => "/",
                },
                self.display_expression(right)?
            )
            .unwrap(),
        }
        Ok(s)
    }
}
