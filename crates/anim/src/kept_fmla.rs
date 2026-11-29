//! Animation value formulas (ECMA-376 Part 1 §19.5.79 `tav@fmla` and the string values of
//! `p:anim`): numbers, the shape's own properties (`#ppt_x`, `#ppt_y`, `#ppt_w`, `#ppt_h`, `#r`),
//! `$` (the keyframe value), `+ - * / ^`, parentheses, unary minus and a few functions.
//! Parsed once into a tree; evaluating it never panics.

/// Longest formula accepted (characters); bounds the tree size and so the evaluation depth.
const MAX_LEN: usize = 512;
/// Deepest nesting of parentheses, functions and unary minus.
const MAX_DEPTH: usize = 32;

/// A shape property a formula can read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Var {
    X,
    Y,
    W,
    H,
    R,
}

/// The shape's own values of the properties: centre and size as slide fractions, rotation in degrees.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Base {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub r: f64,
}

impl Base {
    pub fn get(&self, v: Var) -> f64 {
        match v {
            Var::X => self.x,
            Var::Y => self.y,
            Var::W => self.w,
            Var::H => self.h,
            Var::R => self.r,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Func {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Abs,
    Sqrt,
    Rand,
    Max,
    Min,
}

/// A parsed formula.
#[derive(Clone, Debug)]
pub(crate) enum Expr {
    Num(f64),
    Var(Var),
    Dollar,
    Neg(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    Call(Func, Vec<Expr>),
}

impl Expr {
    /// `a + b`.
    pub fn add(a: Expr, b: Expr) -> Expr {
        Expr::Bin(Op::Add, Box::new(a), Box::new(b))
    }

    /// Parse `s`; `None` when it is not a formula this reader understands.
    pub fn parse(s: &str) -> Option<Expr> {
        if s.len() > MAX_LEN {
            return None;
        }
        let toks = lex(s)?;
        let mut p = Parser { toks, at: 0, depth: 0 };
        let e = p.expr()?;
        (p.at == p.toks.len()).then_some(e)
    }

    /// Value with the shape's `base` properties and `$` = `dollar`.
    pub fn eval(&self, base: &Base, dollar: f64) -> f64 {
        match self {
            Expr::Num(n) => *n,
            Expr::Var(v) => base.get(*v),
            Expr::Dollar => dollar,
            Expr::Neg(a) => -a.eval(base, dollar),
            Expr::Bin(op, a, b) => {
                let (a, b) = (a.eval(base, dollar), b.eval(base, dollar));
                match op {
                    Op::Add => a + b,
                    Op::Sub => a - b,
                    Op::Mul => a * b,
                    Op::Div => a / b,
                    Op::Pow => a.powf(b),
                }
            }
            Expr::Call(f, args) => {
                let arg = |i: usize| args.get(i).map_or(0.0, |a| a.eval(base, dollar));
                match f {
                    Func::Sin => arg(0).sin(),
                    Func::Cos => arg(0).cos(),
                    Func::Tan => arg(0).tan(),
                    Func::Asin => arg(0).asin(),
                    Func::Acos => arg(0).acos(),
                    Func::Atan => arg(0).atan(),
                    Func::Abs => arg(0).abs(),
                    Func::Sqrt => arg(0).sqrt(),
                    // A slide show plays the same every time: the middle of the random range.
                    Func::Rand => arg(0) / 2.0,
                    Func::Max => arg(0).max(arg(1)),
                    Func::Min => arg(0).min(arg(1)),
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Name(String),
    Prop(String),
    Dollar,
    Sym(char),
}

fn lex(s: &str) -> Option<Vec<Tok>> {
    let mut out = vec![];
    let mut it = s.chars().peekable();
    while let Some(&c) = it.peek() {
        if c.is_whitespace() {
            it.next();
        } else if c.is_ascii_digit() || c == '.' {
            let mut n = String::new();
            while let Some(&d) = it.peek() {
                if d.is_ascii_digit() || d == '.' {
                    n.push(d);
                    it.next();
                } else {
                    break;
                }
            }
            out.push(Tok::Num(n.parse().ok()?));
        } else if c == '#' || c.is_ascii_alphabetic() || c == '_' {
            it.next();
            let mut n = String::new();
            if c != '#' {
                n.push(c);
            }
            while let Some(&d) = it.peek() {
                if d.is_ascii_alphanumeric() || d == '_' {
                    n.push(d);
                    it.next();
                } else {
                    break;
                }
            }
            out.push(if c == '#' { Tok::Prop(n) } else { Tok::Name(n) });
        } else if c == '$' {
            it.next();
            out.push(Tok::Dollar);
        } else if "+-*/^(),".contains(c) {
            it.next();
            out.push(Tok::Sym(c));
        } else {
            return None;
        }
    }
    Some(out)
}

fn prop(n: &str) -> Option<Var> {
    Some(match n {
        "ppt_x" => Var::X,
        "ppt_y" => Var::Y,
        "ppt_w" => Var::W,
        "ppt_h" => Var::H,
        "r" | "style.rotation" => Var::R,
        _ => return None,
    })
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(&Tok::Sym(c)) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn expr(&mut self) -> Option<Expr> {
        let mut a = self.term()?;
        loop {
            let op = if self.eat('+') {
                Op::Add
            } else if self.eat('-') {
                Op::Sub
            } else {
                return Some(a);
            };
            a = Expr::Bin(op, Box::new(a), Box::new(self.term()?));
        }
    }

    fn term(&mut self) -> Option<Expr> {
        let mut a = self.unary()?;
        loop {
            let op = if self.eat('*') {
                Op::Mul
            } else if self.eat('/') {
                Op::Div
            } else {
                return Some(a);
            };
            a = Expr::Bin(op, Box::new(a), Box::new(self.unary()?));
        }
    }

    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        if self.depth >= MAX_DEPTH {
            return None;
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    fn unary(&mut self) -> Option<Expr> {
        if self.eat('-') {
            return self.nested(|p| p.unary().map(|e| Expr::Neg(Box::new(e))));
        }
        if self.eat('+') {
            return self.nested(Self::unary);
        }
        let a = self.atom()?;
        if self.eat('^') {
            let b = self.nested(Self::unary)?;
            return Some(Expr::Bin(Op::Pow, Box::new(a), Box::new(b)));
        }
        Some(a)
    }

    fn atom(&mut self) -> Option<Expr> {
        let t = self.peek()?.clone();
        self.at += 1;
        match t {
            Tok::Num(n) => Some(Expr::Num(n)),
            Tok::Dollar => Some(Expr::Dollar),
            Tok::Prop(n) => prop(&n).map(Expr::Var),
            Tok::Sym('(') => {
                let e = self.nested(Self::expr)?;
                self.eat(')').then_some(e)
            }
            Tok::Name(n) => {
                let (f, argc) = match n.as_str() {
                    "pi" => return Some(Expr::Num(std::f64::consts::PI)),
                    "e" => return Some(Expr::Num(std::f64::consts::E)),
                    "sin" => (Func::Sin, 1),
                    "cos" => (Func::Cos, 1),
                    "tan" => (Func::Tan, 1),
                    "asin" => (Func::Asin, 1),
                    "acos" => (Func::Acos, 1),
                    "atan" => (Func::Atan, 1),
                    "abs" => (Func::Abs, 1),
                    "sqrt" => (Func::Sqrt, 1),
                    "rand" => (Func::Rand, 1),
                    "max" => (Func::Max, 2),
                    "min" => (Func::Min, 2),
                    other => return prop(other).map(Expr::Var),
                };
                if !self.eat('(') {
                    return None;
                }
                let mut args = vec![];
                for i in 0..argc {
                    if i > 0 && !self.eat(',') {
                        return None;
                    }
                    args.push(self.nested(Self::expr)?);
                }
                self.eat(')').then_some(Expr::Call(f, args))
            }
            Tok::Sym(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(s: &str) -> f64 {
        let base = Base { x: 0.5, y: 0.25, w: 0.2, h: 0.1, r: 30.0 };
        Expr::parse(s).map_or(f64::NAN, |e| e.eval(&base, 0.5))
    }

    #[test]
    fn precedence_and_functions() {
        assert!((ev("1+2*3") - 7.0).abs() < 1e-12);
        assert!((ev("-2^2") + 4.0).abs() < 1e-12);
        assert!((ev("(1+2)*3") - 9.0).abs() < 1e-12);
        assert!((ev("#ppt_x+$*0.2") - 0.6).abs() < 1e-12);
        assert!((ev("max(#ppt_w, #ppt_h)") - 0.2).abs() < 1e-12);
        assert!((ev("cos(pi)") + 1.0).abs() < 1e-12);
    }

    #[test]
    fn hostile_formulas_are_refused() {
        for s in ["", "1+", "(((1", "#nope", "foo(1)", "1 ? 2", "max(1)", &"(".repeat(400), &"-".repeat(400)] {
            assert!(Expr::parse(s).is_none(), "{s:?}");
        }
        assert!(Expr::parse(&"1+".repeat(300)).is_none());
    }
}
