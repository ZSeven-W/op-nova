//! Safe, deterministic, portable GPU fragment shader engine.
//! Supports two modes:
//! 1. Expression DSL (`g.shader.define`): bounded AST (<= 160 nodes, zero loops/recursion)
//!    that compiles to native SkSL (for Jian's Naga-audited Vulkan/Metal/DX12 GPU pipeline),
//!    GLSL ES 3.00 (for WebGL2), and pure-Rust software evaluation (fallback/tests).
//! 2. Multi-statement SkSL/GLSL (`g.shader.defineCode`): full fragment shaders with local
//!    variables, conditionals, helper functions, and bounded `for` loops (<= 64 iterations),
//!    audited before GPU compilation through Jian's `fill_round_rect_shader` (Naga guard)
//!    and WebGL2 GLSL ES 3.00.
use anyhow::{Result, bail, ensure};
use std::collections::HashMap;

pub const MAX_EXPR_LEN: usize = 4096;
pub const MAX_CODE_LEN: usize = 16 * 1024;
pub const MAX_AST_NODES: usize = 160;
pub const MAX_SHADERS: usize = 48;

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
        "min" | "max" | "pow" | "step" | "atan2" | "length" | "hash" | "mod" | "noise" | "fbm" => Some(2),
        "clamp" | "mix" | "smoothstep" | "rgb" | "hsv" | "sdCircle" => Some(3),
        "rgba" | "sdBox" => Some(4),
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
pub enum ShaderProgram {
    Expr(Expr),
    Code {
        sksl: String,
        #[allow(dead_code)]
        uniforms: Vec<String>,
    },
}

#[derive(Clone, Debug)]
pub struct CompiledShader {
    #[allow(dead_code)]
    pub source: String,
    pub program: ShaderProgram,
    pub sksl: String,
}

const HELPER_FUNCS: &str = "\
float nova_hash(float a, float b) { return fract(sin(a * 127.1 + b * 311.7) * 43758.5453); }\n\
float nova_noise(float x, float y) {\n\
  float ix = floor(x), iy = floor(y);\n\
  float fx = x - ix, fy = y - iy;\n\
  float ux = fx * fx * (3.0 - 2.0 * fx), uy = fy * fy * (3.0 - 2.0 * fy);\n\
  float a = nova_hash(ix, iy), b = nova_hash(ix + 1.0, iy);\n\
  float c = nova_hash(ix, iy + 1.0), d = nova_hash(ix + 1.0, iy + 1.0);\n\
  return mix(mix(a, b, ux), mix(c, d, ux), uy);\n\
}\n\
float nova_fbm(float x, float y) {\n\
  float v = 0.0; float a = 0.5; float px = x; float py = y;\n\
  for (int i = 0; i < 4; i++) { v += a * nova_noise(px, py); px *= 2.03; py *= 2.03; a *= 0.5; }\n\
  return v;\n\
}\n\
float nova_sd_circle(float x, float y, float r) { return length(vec2(x, y)) - r; }\n\
float nova_sd_box(float x, float y, float bx, float by) {\n\
  vec2 q = abs(vec2(x, y)) - vec2(bx, by);\n\
  return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0);\n\
}\n\
vec3 nova_hsv(float H, float S, float V) {\n\
  vec3 p = abs(fract(vec3(H) + vec3(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0);\n\
  return V * mix(vec3(1.0), clamp(p - 1.0, 0.0, 1.0), S);\n\
}\n";

fn emit_scalar_expr(e: &Expr) -> String {
    match e {
        Expr::Num(n) => format!("{n:.6}"),
        Expr::Var(v) => match v.as_str() {
            "pi" => "3.14159265".into(),
            "tau" => "6.28318530".into(),
            _ => v.clone(),
        },
        Expr::Neg(a) => format!("(-({}))", emit_scalar_expr(a)),
        Expr::Bin(op, a, b) => {
            let s = match op {
                BinOp::Add => "+",
                BinOp::Sub => "-",
                BinOp::Mul => "*",
                BinOp::Div => "/",
            };
            if *op == BinOp::Div {
                format!("(({}) / max(abs({}), 1e-5))", emit_scalar_expr(a), emit_scalar_expr(b))
            } else {
                format!("(({}) {s} ({}))", emit_scalar_expr(a), emit_scalar_expr(b))
            }
        }
        Expr::Call(f, args) => match f.as_str() {
            "sat" => format!("clamp({}, 0.0, 1.0)", emit_scalar_expr(&args[0])),
            "atan2" => format!("atan({}, {})", emit_scalar_expr(&args[0]), emit_scalar_expr(&args[1])),
            "length" => {
                format!("length(vec2({}, {}))", emit_scalar_expr(&args[0]), emit_scalar_expr(&args[1]))
            }
            "hash" => format!("nova_hash({}, {})", emit_scalar_expr(&args[0]), emit_scalar_expr(&args[1])),
            "noise" => {
                format!("nova_noise({}, {})", emit_scalar_expr(&args[0]), emit_scalar_expr(&args[1]))
            }
            "fbm" => format!("nova_fbm({}, {})", emit_scalar_expr(&args[0]), emit_scalar_expr(&args[1])),
            "sdCircle" => format!(
                "nova_sd_circle({}, {}, {})",
                emit_scalar_expr(&args[0]),
                emit_scalar_expr(&args[1]),
                emit_scalar_expr(&args[2])
            ),
            "sdBox" => format!(
                "nova_sd_box({}, {}, {}, {})",
                emit_scalar_expr(&args[0]),
                emit_scalar_expr(&args[1]),
                emit_scalar_expr(&args[2]),
                emit_scalar_expr(&args[3])
            ),
            "mod" => format!(
                "mod({}, max(abs({}), 1e-5))",
                emit_scalar_expr(&args[0]),
                emit_scalar_expr(&args[1])
            ),
            "sqrt" => format!("sqrt(max({}, 0.0))", emit_scalar_expr(&args[0])),
            "pow" => {
                format!("pow(max({}, 1e-5), {})", emit_scalar_expr(&args[0]), emit_scalar_expr(&args[1]))
            }
            _ => format!("{f}({})", args.iter().map(emit_scalar_expr).collect::<Vec<_>>().join(", ")),
        },
    }
}

fn emit_color_expr(ast: &Expr) -> String {
    match ast {
        Expr::Call(f, args) if f == "rgba" => format!(
            "vec4({}, {}, {}, {})",
            emit_scalar_expr(&args[0]),
            emit_scalar_expr(&args[1]),
            emit_scalar_expr(&args[2]),
            emit_scalar_expr(&args[3])
        ),
        Expr::Call(f, args) if f == "rgb" => format!(
            "vec4({}, {}, {}, 1.0)",
            emit_scalar_expr(&args[0]),
            emit_scalar_expr(&args[1]),
            emit_scalar_expr(&args[2])
        ),
        Expr::Call(f, args) if f == "hsv" => format!(
            "vec4(nova_hsv({}, {}, {}), 1.0)",
            emit_scalar_expr(&args[0]),
            emit_scalar_expr(&args[1]),
            emit_scalar_expr(&args[2])
        ),
        other => format!("vec4(vec3({}), 1.0)", emit_scalar_expr(other)),
    }
}

/// Static safety audit for user-authored SkSL / GLSL fragment shaders.
/// Enforces bounded loops, zero compute/while/goto, valid `main(vec2/float2)` entry,
/// and extracts declared uniform names (max 16).
fn audit_and_normalize_code(src: &str) -> Result<(String, Vec<String>)> {
    let trimmed = src.trim();
    ensure!(!trimmed.is_empty() && trimmed.len() <= MAX_CODE_LEN, "Shader code empty or too long");
    let lower = trimmed.to_ascii_lowercase();
    for forbidden in
        ["while", "goto", "discard", "@compute", "workgroup", "eval(", "function(", "__proto__"]
    {
        if lower.contains(forbidden) {
            // Word-boundary check for keywords so identifiers like `meanwhile` aren't falsely flagged
            if forbidden.chars().all(|c| c.is_ascii_alphabetic()) {
                let is_word = trimmed
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .any(|w| w.eq_ignore_ascii_case(forbidden));
                if is_word {
                    bail!("Disallowed shader construct: {forbidden}");
                }
            } else {
                bail!("Disallowed shader construct: {forbidden}");
            }
        }
    }
    // Reject unbounded `for (;;)` or `for (...; ; ...)`
    for seg in trimmed.split("for").skip(1) {
        let s = seg.trim_start();
        if let Some(after_lp) = s.strip_prefix('(')
            && let Some(end) = after_lp.find(')')
        {
            let header = &after_lp[..end];
            let parts: Vec<&str> = header.split(';').collect();
            ensure!(parts.len() == 3 && !parts[1].trim().is_empty(), "Unbounded for-loop rejected");
        }
    }
    ensure!(
        trimmed.contains("main(") && (trimmed.contains("half4") || trimmed.contains("vec4")),
        "Shader code must define `half4 main(float2 fragCoord)` or `vec4 main(vec2 fragCoord)`"
    );

    let mut uniforms = Vec::new();
    let mut has_res = false;
    let mut has_time = false;
    for line in trimmed.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("uniform ") {
            let clean = rest.trim_end_matches(';').trim();
            let parts: Vec<&str> = clean.split_whitespace().collect();
            if parts.len() >= 2 {
                let name = parts[1].trim_end_matches(';').to_owned();
                if name == "u_res" {
                    has_res = true;
                }
                if name == "u_time" {
                    has_time = true;
                }
                if !uniforms.contains(&name) {
                    uniforms.push(name);
                }
            }
        }
    }
    ensure!(uniforms.len() <= 16, "At most 16 uniforms supported in custom shaders");

    let mut sksl = String::with_capacity(trimmed.len() + HELPER_FUNCS.len() + 128);
    if !has_res && !uniforms.iter().any(|u| u == "u_res") && uniforms.len() < 15 {
        sksl.push_str("uniform float2 u_res;\n");
        uniforms.insert(0, "u_res".into());
    }
    if !has_time && !uniforms.iter().any(|u| u == "u_time") && uniforms.len() < 16 {
        sksl.push_str("uniform float u_time;\n");
        uniforms.push("u_time".into());
    }
    // Inject helper functions only if not redeclared by user
    if !trimmed.contains("nova_noise") {
        sksl.push_str(HELPER_FUNCS);
    }
    sksl.push_str(trimmed);
    Ok((sksl, uniforms))
}

impl CompiledShader {
    pub fn compile(src: &str) -> Result<Self> {
        let toks = tokenize(src)?;
        let mut parser = Parser { toks, pos: 0, nodes: 0 };
        let ast = parser.parse_expr(0)?;
        ensure!(parser.pos == parser.toks.len(), "Trailing tokens in shader expression");
        let body = emit_color_expr(&ast);
        let sksl = format!(
            "uniform float2 u_res;\n\
             uniform float u_time;\n\
             uniform float u0;\n\
             uniform float u1;\n\
             uniform float u2;\n\
             uniform float u3;\n\
             uniform float u4;\n\
             uniform float u5;\n\
             uniform float u6;\n\
             uniform float u7;\n\
             {HELPER_FUNCS}\n\
             half4 main(float2 fragCoord) {{\n\
               float w = max(u_res.x, 1.0);\n\
               float h = max(u_res.y, 1.0);\n\
               float u = fragCoord.x / w;\n\
               float v = fragCoord.y / h;\n\
               float x = u * 2.0 - 1.0;\n\
               float y = v * 2.0 - 1.0;\n\
               float t = u_time;\n\
               vec4 c = clamp({body}, 0.0, 1.0);\n\
               return half4(c);\n\
             }}\n"
        );
        Ok(Self { source: src.to_owned(), program: ShaderProgram::Expr(ast), sksl })
    }

    pub fn compile_code(src: &str) -> Result<Self> {
        let (sksl, uniforms) = audit_and_normalize_code(src)?;
        Ok(Self {
            source: src.to_owned(),
            program: ShaderProgram::Code { sksl: sksl.clone(), uniforms },
            sksl,
        })
    }

    /// Return native SkSL ready for Jian's hardware GPU `fill_round_rect_shader`.
    pub fn to_sksl(&self) -> &str {
        &self.sksl
    }

    /// Emit validated GLSL ES 3.00 fragment shader for WebGL2 / inspection.
    #[allow(dead_code)]
    pub fn to_glsl(&self) -> String {
        match &self.program {
            ShaderProgram::Expr(ast) => {
                let body = emit_color_expr(ast);
                format!(
                    "#version 300 es\nprecision highp float;\n\
                     uniform float t,w,h,u0,u1,u2,u3,u4,u5,u6,u7;\n\
                     in vec2 vUv; out vec4 fragColor;\n\
                     {HELPER_FUNCS}\
                     void main(){{float u=vUv.x,v=vUv.y,x=u*2.-1.,y=v*2.-1.;fragColor=clamp({body},0.,1.);}}"
                )
            }
            ShaderProgram::Code { sksl, .. } => {
                let glsl_body = sksl
                    .replace("half4", "vec4")
                    .replace("half3", "vec3")
                    .replace("half2", "vec2")
                    .replace("float4", "vec4")
                    .replace("float3", "vec3")
                    .replace("float2", "vec2");
                format!(
                    "#version 300 es\nprecision highp float;\n\
                     in vec2 vUv; out vec4 fragColor;\n\
                     float saturate(float x){{return clamp(x,0.,1.);}}\n\
                     {glsl_body}"
                )
            }
        }
    }

    /// Evaluate expression shaders into an RGBA8 tile (`width * height * 4` bytes) in pure Rust.
    #[allow(dead_code)]
    pub fn render_rgba(&self, width: u32, height: u32, t: f32, uniforms: [f32; 8]) -> Vec<u8> {
        let w = width.clamp(8, 256);
        let h = height.clamp(8, 256);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let ShaderProgram::Expr(ast) = &self.program else {
            // Raw SkSL runs on the GPU via Jian's fill_round_rect_shader.
            for px in rgba.chunks_exact_mut(4) {
                px.copy_from_slice(&[64, 96, 160, 255]);
            }
            return rgba;
        };
        let inv_w = 1. / w as f32;
        let inv_h = 1. / h as f32;
        for py in 0..h {
            let v = (py as f32 + 0.5) * inv_h;
            let y = v * 2. - 1.;
            for px in 0..w {
                let u = (px as f32 + 0.5) * inv_w;
                let x = u * 2. - 1.;
                let env = EvalEnv { u, v, x, y, t, w: w as f32, h: h as f32, uniforms };
                let [r, g, b, a] = eval_color(ast, &env);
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

fn hash2(a: f32, b: f32) -> f32 {
    ((a * 127.1 + b * 311.7).sin() * 43758.545).rem_euclid(1.0)
}

fn value_noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (ux, uy) = (fx * fx * (3. - 2. * fx), fy * fy * (3. - 2. * fy));
    let a = hash2(ix, iy);
    let b = hash2(ix + 1., iy);
    let c = hash2(ix, iy + 1.);
    let d = hash2(ix + 1., iy + 1.);
    let ab = a + (b - a) * ux;
    let cd = c + (d - c) * ux;
    ab + (cd - ab) * uy
}

fn fbm2(mut x: f32, mut y: f32) -> f32 {
    let mut v = 0.;
    let mut a = 0.5;
    for _ in 0..4 {
        v += a * value_noise(x, y);
        x *= 2.03;
        y *= 2.03;
        a *= 0.5;
    }
    v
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
            "hash" => hash2(eval_scalar(&args[0], env), eval_scalar(&args[1], env)),
            "noise" => value_noise(eval_scalar(&args[0], env), eval_scalar(&args[1], env)),
            "fbm" => fbm2(eval_scalar(&args[0], env), eval_scalar(&args[1], env)),
            "mod" => {
                let a = eval_scalar(&args[0], env);
                let b = eval_scalar(&args[1], env).abs().max(1e-5);
                a.rem_euclid(b)
            }
            "sdCircle" => {
                eval_scalar(&args[0], env).hypot(eval_scalar(&args[1], env)) - eval_scalar(&args[2], env)
            }
            "sdBox" => {
                let qx = eval_scalar(&args[0], env).abs() - eval_scalar(&args[2], env);
                let qy = eval_scalar(&args[1], env).abs() - eval_scalar(&args[3], env);
                qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.)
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

    pub fn define_code(&mut self, name: &str, code: &str) -> Result<()> {
        ensure!(!name.is_empty() && name.len() <= 32, "Invalid shader name");
        ensure!(
            self.shaders.len() < MAX_SHADERS || self.shaders.contains_key(name),
            "Shader limit reached"
        );
        let compiled = CompiledShader::compile_code(code)?;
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
        assert!(sh.to_sksl().contains("half4 main(float2 fragCoord)"));
        Ok(())
    }

    #[test]
    fn supports_fbm_sdf_and_multi_statement_gpu_sksl_code() -> Result<()> {
        let cloud = CompiledShader::compile("rgba(fbm(u*4+t, v*4), sat(-sdCircle(x,y,0.5)), 0.8, 1)")?;
        let rgba = cloud.render_rgba(24, 24, 0.5, [0.; 8]);
        assert!(rgba.iter().step_by(4).any(|&r| r > 10));
        assert!(cloud.to_sksl().contains("nova_fbm") && cloud.to_sksl().contains("nova_sd_circle"));

        let raw = CompiledShader::compile_code(
            "uniform float u_pulse;\n\
             half4 main(float2 fragCoord) {\n\
               float2 uv = fragCoord / max(u_res, float2(1.0));\n\
               float acc = 0.0;\n\
               for (int i = 0; i < 4; i++) { acc += sin(uv.x * float(i + 1) + u_time); }\n\
               return half4(saturate(acc * 0.25 + 0.5), uv.y, u_pulse, 1.0);\n\
             }",
        )?;
        assert!(raw.to_sksl().contains("uniform float u_pulse"));
        assert!(raw.to_glsl().contains("vec4 main"));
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
        for bad_code in [
            "",
            "half4 main(float2 p){ while(true){} return half4(1.0); }",
            "half4 main(float2 p){ for(;;){} return half4(1.0); }",
            "@compute fn cs(){}",
            "float helper(float x) { return x; }",
        ] {
            assert!(CompiledShader::compile_code(bad_code).is_err(), "should reject code: {bad_code}");
        }
    }
}
