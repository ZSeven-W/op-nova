//! Safe, deterministic, portable fragment shader expression DSL.
//! Bounded AST (max 128 nodes, zero loops, zero recursion, zero arbitrary code),
//! compiling to both fast Rust pixel evaluation (for desktop GPU texture blits)
//! and validated GLSL ES 3.00 / 1.00 (for WebGL / WeChat).
use anyhow::{Result, bail, ensure};
use std::collections::HashMap;

pub const MAX_EXPR_LEN: usize = 2048;
pub const MAX_AST_NODES: usize = 128;
pub const MAX_SHADERS: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f32),
    Var(String),
    Neg(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f32),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
    Comma,
}

fn tokenize(src: &str) -> Result<Vec<Tok>> {
    ensure!(!src.trim().is_empty() && src.len() <= MAX_EXPR_LEN, "Shader expression empty or too long");
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        match b {
            b'+' => {
                out.push(Tok::Plus);
                i += 1;
            }
            b'-' => {
                out.push(Tok::Minus);
                i += 1;
            }
            b'*' => {
                out.push(Tok::Star);
                i += 1;
            }
            b'/' => {
                out.push(Tok::Slash);
                i += 1;
            }
            b'(' => {
                out.push(Tok::LParen);
                i += 1;
            }
            b')' => {
                out.push(Tok::RParen);
                i += 1;
            }
            b',' => {
                out.push(Tok::Comma);
                i += 1;
            }
            b'0'..=b'9' | b'.' => {
                let start = i;
                let mut dot = b == b'.';
                i += 1;
                while i < bytes.len() {
                    let c = bytes[i];
                    if c.is_ascii_digit() {
                        i += 1;
                    } else if c == b'.' && !dot {
                        dot = true;
                        i += 1;
                    } else {
                        break;
                    }
                }
                let n: f32 = src[start..i].parse().map_err(|_| anyhow::anyhow!("Invalid number"))?;
                ensure!(n.is_finite(), "Non-finite shader constant");
                out.push(Tok::Num(n));
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let start = i;
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let ident = &src[start..i];
                ensure!(ident.len() <= 24, "Identifier too long");
                out.push(Tok::Ident(ident.to_owned()));
            }
            _ => bail!("Disallowed character in shader expression"),
        }
    }
    Ok(out)
}

fn allowed_var(name: &str) -> bool {
    matches!(
        name,
        "u" | "v"
            | "x"
            | "y"
            | "t"
            | "w"
            | "h"
            | "pi"
            | "tau"
            | "u0"
            | "u1"
            | "u2"
            | "u3"
            | "u4"
            | "u5"
            | "u6"
            | "u7"
    )
}

fn expected_arity(func: &str) -> Option<usize> {
    match func {
        "sin" | "cos" | "tan" | "abs" | "sqrt" | "floor" | "fract" | "exp" | "sat" => Some(1),
        "min" | "max" | "pow" | "step" | "atan2" | "length" | "hash" => Some(2),
        "clamp" | "mix" | "smoothstep" | "rgb" | "hsv" => Some(3),
        "rgba" => Some(4),
        _ => None,
    }
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
    nodes: usize,
}

impl Parser {
    fn bump(&mut self) -> Result<()> {
        self.nodes += 1;
        ensure!(self.nodes <= MAX_AST_NODES, "Shader AST exceeds complexity budget");
        Ok(())
    }
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn parse_expr(&mut self, depth: u8) -> Result<Expr> {
        ensure!(depth <= 20, "Shader expression nesting too deep");
        let mut left = self.parse_term(depth + 1)?;
        while let Some(tok) = self.peek() {
            let op = match tok {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => break,
            };
            self.pos += 1;
            let right = self.parse_term(depth + 1)?;
            self.bump()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }
    fn parse_term(&mut self, depth: u8) -> Result<Expr> {
        let mut left = self.parse_unary(depth + 1)?;
        while let Some(tok) = self.peek() {
            let op = match tok {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                _ => break,
            };
            self.pos += 1;
            let right = self.parse_unary(depth + 1)?;
            self.bump()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }
    fn parse_unary(&mut self, depth: u8) -> Result<Expr> {
        if matches!(self.peek(), Some(Tok::Minus)) {
            self.pos += 1;
            let inner = self.parse_unary(depth + 1)?;
            self.bump()?;
            return Ok(Expr::Neg(Box::new(inner)));
        }
        if matches!(self.peek(), Some(Tok::Plus)) {
            self.pos += 1;
            return self.parse_unary(depth + 1);
        }
        self.parse_primary(depth + 1)
    }
    fn parse_primary(&mut self, depth: u8) -> Result<Expr> {
        ensure!(depth <= 24, "Shader expression nesting too deep");
        let tok = self.peek().cloned().ok_or_else(|| anyhow::anyhow!("Unexpected end of shader"))?;
        match tok {
            Tok::Num(n) => {
                self.pos += 1;
                self.bump()?;
                Ok(Expr::Num(n))
            }
            Tok::LParen => {
                self.pos += 1;
                let e = self.parse_expr(depth + 1)?;
                ensure!(matches!(self.peek(), Some(Tok::RParen)), "Missing ')'");
                self.pos += 1;
                Ok(e)
            }
            Tok::Ident(name) => {
                self.pos += 1;
                if matches!(self.peek(), Some(Tok::LParen)) {
                    let arity = expected_arity(&name)
                        .ok_or_else(|| anyhow::anyhow!("Unknown shader function: {name}"))?;
                    self.pos += 1;
                    let mut args = Vec::with_capacity(arity);
                    if !matches!(self.peek(), Some(Tok::RParen)) {
                        loop {
                            args.push(self.parse_expr(depth + 1)?);
                            if matches!(self.peek(), Some(Tok::Comma)) {
                                self.pos += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    ensure!(matches!(self.peek(), Some(Tok::RParen)), "Missing ')' after {name}");
                    self.pos += 1;
                    ensure!(args.len() == arity, "Function {name} expects {arity} args");
                    self.bump()?;
                    Ok(Expr::Call(name, args))
                } else {
                    ensure!(allowed_var(&name), "Unknown shader variable: {name}");
                    self.bump()?;
                    Ok(Expr::Var(name))
                }
            }
            _ => bail!("Unexpected token in shader expression"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct CompiledShader {
    #[allow(dead_code)]
    pub source: String,
    pub ast: Expr,
}

impl CompiledShader {
    pub fn compile(src: &str) -> Result<Self> {
        let toks = tokenize(src)?;
        let mut parser = Parser { toks, pos: 0, nodes: 0 };
        let ast = parser.parse_expr(0)?;
        ensure!(parser.pos == parser.toks.len(), "Trailing tokens in shader expression");
        Ok(Self { source: src.to_owned(), ast })
    }

    /// Emit validated GLSL ES 3.00 fragment shader body for WebGL / inspection.
    #[allow(dead_code)]
    pub fn to_glsl(&self) -> String {
        fn emit_scalar(e: &Expr) -> String {
            match e {
                Expr::Num(n) => format!("{n:.6}"),
                Expr::Var(v) => match v.as_str() {
                    "pi" => "3.14159265".into(),
                    "tau" => "6.28318530".into(),
                    _ => v.clone(),
                },
                Expr::Neg(a) => format!("(-({}))", emit_scalar(a)),
                Expr::Bin(op, a, b) => {
                    let s = match op {
                        BinOp::Add => "+",
                        BinOp::Sub => "-",
                        BinOp::Mul => "*",
                        BinOp::Div => "/",
                    };
                    if *op == BinOp::Div {
                        format!("(({}) / max(abs({}), 1e-5))", emit_scalar(a), emit_scalar(b))
                    } else {
                        format!("(({}) {s} ({}))", emit_scalar(a), emit_scalar(b))
                    }
                }
                Expr::Call(f, args) => match f.as_str() {
                    "sat" => format!("clamp({}, 0.0, 1.0)", emit_scalar(&args[0])),
                    "atan2" => format!("atan({}, {})", emit_scalar(&args[0]), emit_scalar(&args[1])),
                    "length" => {
                        format!("length(vec2({}, {}))", emit_scalar(&args[0]), emit_scalar(&args[1]))
                    }
                    "hash" => format!("nova_hash({}, {})", emit_scalar(&args[0]), emit_scalar(&args[1])),
                    "sqrt" => format!("sqrt(max({}, 0.0))", emit_scalar(&args[0])),
                    "pow" => {
                        format!("pow(max({}, 1e-5), {})", emit_scalar(&args[0]), emit_scalar(&args[1]))
                    }
                    _ => format!("{f}({})", args.iter().map(emit_scalar).collect::<Vec<_>>().join(", ")),
                },
            }
        }
        let body = match &self.ast {
            Expr::Call(f, args) if f == "rgba" => format!(
                "vec4({}, {}, {}, {})",
                emit_scalar(&args[0]),
                emit_scalar(&args[1]),
                emit_scalar(&args[2]),
                emit_scalar(&args[3])
            ),
            Expr::Call(f, args) if f == "rgb" => format!(
                "vec4({}, {}, {}, 1.0)",
                emit_scalar(&args[0]),
                emit_scalar(&args[1]),
                emit_scalar(&args[2])
            ),
            Expr::Call(f, args) if f == "hsv" => format!(
                "vec4(nova_hsv({}, {}, {}), 1.0)",
                emit_scalar(&args[0]),
                emit_scalar(&args[1]),
                emit_scalar(&args[2])
            ),
            other => format!("vec4(vec3({}), 1.0)", emit_scalar(other)),
        };
        format!(
            "#version 300 es\nprecision highp float;\n\
             uniform float t,w,h,u0,u1,u2,u3,u4,u5,u6,u7;\n\
             in vec2 vUv; out vec4 fragColor;\n\
             float nova_hash(float a,float b){{return fract(sin(a*127.1+b*311.7)*43758.5453);}}\n\
             vec3 nova_hsv(float H,float S,float V){{vec3 p=abs(fract(vec3(H)+vec3(0.,2./3.,1./3.))*6.-3.);return V*mix(vec3(1.),clamp(p-1.,0.,1.),S);}}\n\
             void main(){{float u=vUv.x,v=vUv.y,x=u*2.-1.,y=v*2.-1.;fragColor=clamp({body},0.,1.);}}"
        )
    }

    /// Evaluate the shader into an RGBA8 tile (`width * height * 4` bytes) in pure Rust.
    pub fn render_rgba(&self, width: u32, height: u32, t: f32, uniforms: [f32; 8]) -> Vec<u8> {
        let w = width.clamp(8, 256);
        let h = height.clamp(8, 256);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let inv_w = 1. / w as f32;
        let inv_h = 1. / h as f32;
        for py in 0..h {
            let v = (py as f32 + 0.5) * inv_h;
            let y = v * 2. - 1.;
            for px in 0..w {
                let u = (px as f32 + 0.5) * inv_w;
                let x = u * 2. - 1.;
                let env = EvalEnv { u, v, x, y, t, w: w as f32, h: h as f32, uniforms };
                let [r, g, b, a] = eval_color(&self.ast, &env);
                let idx = ((py * w + px) * 4) as usize;
                rgba[idx] = (r.clamp(0., 1.) * 255.).round() as u8;
                rgba[idx + 1] = (g.clamp(0., 1.) * 255.).round() as u8;
                rgba[idx + 2] = (b.clamp(0., 1.) * 255.).round() as u8;
                rgba[idx + 3] = (a.clamp(0., 1.) * 255.).round() as u8;
            }
        }
        rgba
    }
}

struct EvalEnv {
    u: f32,
    v: f32,
    x: f32,
    y: f32,
    t: f32,
    w: f32,
    h: f32,
    uniforms: [f32; 8],
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let f = |k: f32| {
        let p = ((h + k).rem_euclid(1.0) * 6.0 - 3.0).abs();
        v * (1.0 + ((p - 1.0).clamp(0.0, 1.0) - 1.0) * s.clamp(0., 1.))
    };
    [f(0.), f(2. / 3.), f(1. / 3.)]
}

fn eval_scalar(e: &Expr, env: &EvalEnv) -> f32 {
    let val = match e {
        Expr::Num(n) => *n,
        Expr::Var(s) => match s.as_str() {
            "u" => env.u,
            "v" => env.v,
            "x" => env.x,
            "y" => env.y,
            "t" => env.t,
            "w" => env.w,
            "h" => env.h,
            "pi" => std::f32::consts::PI,
            "tau" => std::f32::consts::TAU,
            "u0" => env.uniforms[0],
            "u1" => env.uniforms[1],
            "u2" => env.uniforms[2],
            "u3" => env.uniforms[3],
            "u4" => env.uniforms[4],
            "u5" => env.uniforms[5],
            "u6" => env.uniforms[6],
            "u7" => env.uniforms[7],
            _ => 0.,
        },
        Expr::Neg(a) => -eval_scalar(a, env),
        Expr::Bin(op, a, b) => {
            let l = eval_scalar(a, env);
            let r = eval_scalar(b, env);
            match op {
                BinOp::Add => l + r,
                BinOp::Sub => l - r,
                BinOp::Mul => l * r,
                BinOp::Div => l / if r.abs() < 1e-5 { 1e-5_f32.copysign(r) } else { r },
            }
        }
        Expr::Call(f, args) => match f.as_str() {
            "sin" => eval_scalar(&args[0], env).sin(),
            "cos" => eval_scalar(&args[0], env).cos(),
            "tan" => eval_scalar(&args[0], env).tan().clamp(-1e4, 1e4),
            "abs" => eval_scalar(&args[0], env).abs(),
            "sqrt" => eval_scalar(&args[0], env).max(0.).sqrt(),
            "floor" => eval_scalar(&args[0], env).floor(),
            "fract" => eval_scalar(&args[0], env).rem_euclid(1.0),
            "exp" => eval_scalar(&args[0], env).clamp(-20., 20.).exp(),
            "sat" => eval_scalar(&args[0], env).clamp(0., 1.),
            "min" => eval_scalar(&args[0], env).min(eval_scalar(&args[1], env)),
            "max" => eval_scalar(&args[0], env).max(eval_scalar(&args[1], env)),
            "pow" => eval_scalar(&args[0], env).max(1e-5).powf(eval_scalar(&args[1], env).clamp(-16., 16.)),
            "step" => {
                if eval_scalar(&args[1], env) < eval_scalar(&args[0], env) {
                    0.
                } else {
                    1.
                }
            }
            "atan2" => eval_scalar(&args[0], env).atan2(eval_scalar(&args[1], env)),
            "length" => eval_scalar(&args[0], env).hypot(eval_scalar(&args[1], env)),
            "hash" => {
                let a = eval_scalar(&args[0], env);
                let b = eval_scalar(&args[1], env);
                ((a * 127.1 + b * 311.7).sin() * 43758.545).rem_euclid(1.0)
            }
            "clamp" => {
                let x = eval_scalar(&args[0], env);
                let lo = eval_scalar(&args[1], env);
                let hi = eval_scalar(&args[2], env);
                x.clamp(lo.min(hi), lo.max(hi))
            }
            "mix" => {
                let a = eval_scalar(&args[0], env);
                let b = eval_scalar(&args[1], env);
                let t = eval_scalar(&args[2], env);
                a + (b - a) * t
            }
            "smoothstep" => {
                let e0 = eval_scalar(&args[0], env);
                let e1 = eval_scalar(&args[1], env);
                let x = eval_scalar(&args[2], env);
                let u = ((x - e0) / (e1 - e0).abs().max(1e-5)).clamp(0., 1.);
                u * u * (3. - 2. * u)
            }
            _ => 0.,
        },
    };
    if val.is_finite() { val } else { 0. }
}

fn eval_color(e: &Expr, env: &EvalEnv) -> [f32; 4] {
    match e {
        Expr::Call(f, args) if f == "rgba" => [
            eval_scalar(&args[0], env),
            eval_scalar(&args[1], env),
            eval_scalar(&args[2], env),
            eval_scalar(&args[3], env),
        ],
        Expr::Call(f, args) if f == "rgb" => {
            [eval_scalar(&args[0], env), eval_scalar(&args[1], env), eval_scalar(&args[2], env), 1.0]
        }
        Expr::Call(f, args) if f == "hsv" => {
            let [r, g, b] = hsv_to_rgb(
                eval_scalar(&args[0], env),
                eval_scalar(&args[1], env),
                eval_scalar(&args[2], env),
            );
            [r, g, b, 1.0]
        }
        other => {
            let v = eval_scalar(other, env);
            [v, v, v, 1.0]
        }
    }
}

#[derive(Default)]
pub struct ShaderLibrary {
    pub shaders: HashMap<String, CompiledShader>,
}

impl ShaderLibrary {
    pub fn define(&mut self, name: &str, expr: &str) -> Result<()> {
        ensure!(!name.is_empty() && name.len() <= 32, "Invalid shader name");
        ensure!(
            self.shaders.len() < MAX_SHADERS || self.shaders.contains_key(name),
            "Shader limit reached"
        );
        let compiled = CompiledShader::compile(expr)?;
        self.shaders.insert(name.to_owned(), compiled);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_evaluates_and_emits_glsl_for_plasma_shader() -> Result<()> {
        let sh = CompiledShader::compile("hsv(0.5 + 0.25 * sin(u * 6.0 + t), 0.85, 0.9)")?;
        let rgba = sh.render_rgba(32, 32, 1.2, [0.; 8]);
        assert_eq!(rgba.len(), 32 * 32 * 4);
        assert!(rgba.iter().step_by(4).any(|&r| r > 40));
        assert!(rgba.iter().skip(3).step_by(4).all(|&a| a == 255));
        let glsl = sh.to_glsl();
        assert!(glsl.contains("#version 300 es") && glsl.contains("nova_hsv"));
        Ok(())
    }

    #[test]
    fn rejects_unsafe_or_malformed_shader_expressions() {
        for bad in [
            "",
            "eval(1)",
            "for(;;){}",
            "u + unknownVar",
            "sin(u, v)",
            "rgba(1, 2, 3)",
            "constructor()",
            &"((((((((((((((((((((((((u))))))))))))))))))))))))",
            &format!("u{}", "+1".repeat(200)),
        ] {
            assert!(CompiledShader::compile(bad).is_err(), "should reject: {bad}");
        }
    }
}
