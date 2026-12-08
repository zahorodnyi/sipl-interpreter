use serde::Serialize;

use crate::span::SourceSpan;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Program {
    pub body: Stmt,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum StmtKind {
    Assign {
        target: Ident,
        value: AExpr,
    },
    Seq(Box<Stmt>, Box<Stmt>),
    If {
        cond: BExpr,
        then_branch: Box<Stmt>,
        else_branch: Box<Stmt>,
    },
    While {
        cond: BExpr,
        body: Box<Stmt>,
    },
    Block(Box<Stmt>),
    Skip,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ident {
    pub name: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AExpr {
    pub kind: AExprKind,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum AExprKind {
    Num(i64),
    Var(String),
    Binary {
        op: AOp,
        lhs: Box<AExpr>,
        rhs: Box<AExpr>,
    },
    Paren(Box<AExpr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AOp {
    Add,
    Sub,
    Mul,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BExpr {
    pub kind: BExprKind,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum BExprKind {
    Compare { op: CmpOp, lhs: AExpr, rhs: AExpr },
    Or(Box<BExpr>, Box<BExpr>),
    Not(Box<BExpr>),
    Paren(Box<BExpr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CmpOp {
    Eq,
    Gt,
}
