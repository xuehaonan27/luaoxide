use super::span::{HasSpan, Span};
use super::token::{Symbol, Token, TokenInner};
use super::visitor::{AstDescend, VisitorMut};

macro_rules! impl_span {
    (
        $name:ident, // Token type to be implemented
        |$s:ident| $span:expr
    ) => {
        impl HasSpan for $name<'_> {
            fn span(&self) -> Span {
                let $s = self;
                $span
            }
        }
    };

    // Tuple struct where self.0 implements [`HasSpan`]
    ($name:ident) => {
        impl_span!($name, |s| s.0.span());
    };

    // Struct where `field` implements [`HasSpan`]
    ($name:ident, $field:ident) => {
        impl_span!($name, |s| s.$field.span());
    };

    // Struct whose span should be the consecutive result from `start` and `end`
    ($name:ident, $start:ident, $end:ident) => {
        impl_span!($name, |s| Span::consecutive(&s.$start, &s.$end));
    };
}

macro_rules! impl_descend {
    ($name:ident: |$s:ident, $v:ident| $descend:expr) => {
        impl<'a> AstDescend<'a> for $name<'a> {
            fn descend_mut<T: VisitorMut<'a>>(&mut self, visitor: &mut T) {
                let $s = self;
                let $v = visitor;
                $descend;
            }
        }
    };
}

/// Holds a significant token and any insignificant tokens (comments, whitespace) around it.
#[derive(Debug, Clone)]
pub struct TokenReference<'a> {
    /// A list of insignificant tokens preceding the `token`.
    pub leading_trivials: Vec<Token<'a>>,
    /// The significant token.
    pub token: Token<'a>,
    /// A list of insignificant tokens following the `token`.
    pub trailing_trivials: Vec<Token<'a>>,
}
impl_span!(TokenReference, token);

/// A `nil` literal.
///
/// Holds a reference to the [`Symbol::Nil`] token.
#[derive(Debug, Clone)]
pub struct NilLit<'a>(pub TokenReference<'a>);
impl_span!(NilLit);

/// A boolean literal.
///
/// Holds a reference to the [`Symbol::True`] or [`Symbol::False`] token.

#[derive(Debug, Clone)]
pub struct BooleanLit<'a>(pub TokenReference<'a>);
impl_span!(BooleanLit);
impl BooleanLit<'_> {
    /// Possible token kinds for this node.
    pub const TOKEN_KINDS: &'static [TokenInner<'static>] = &[
        TokenInner::Symbol(Symbol::True),
        TokenInner::Symbol(Symbol::False),
    ];
}

/// A number literal.
///
/// A reference to the number literal token.
#[derive(Debug, Clone)]
pub struct NumberLit<'a>(pub TokenReference<'a>);
impl_span!(NumberLit);

/// A string literal.
///
/// Holds a reference to the string literal token.
#[derive(Debug, Clone)]
pub struct StringLit<'a>(pub TokenReference<'a>);
impl_span!(StringLit);

/// A name (a.k.a. identifier).
///
/// Holds a reference to the identifier token.
#[derive(Debug, Clone)]
pub struct Name<'a>(pub TokenReference<'a>);
impl_span!(Name);

/// A vararg (`...`).
///
/// Holds a reference to the [`Symbol::Dots`] token.
#[derive(Debug, Clone)]
pub struct VarArgs<'a>(pub TokenReference<'a>);
impl_span!(VarArgs);

macro_rules! define_op {
    (
        $name:ident($name_inner:ident: $ty:ty);
        $($op:ident, $power:expr, $symbol:ident,)+
    ) => {
        #[derive(Debug, Clone)]
        pub enum $name_inner {
            $($op,)+
        }

        impl $name_inner {
            /// Attempts to parse a symbol as an operator.
            /// Returns `Some(op_kind)` on success; None otherwise.
            pub fn from_symbol(symbol: Symbol) -> Option<Self> {
                match symbol {
                    $(Symbol::$symbol => Some(Self::$op),)+
                    _ => None,
                }
            }

            /// Returns the [`Symbol`] corresponding to the operator.
            pub fn as_symbol(self) -> Symbol {
                match self {
                    $(Self::$op => Symbol::$symbol,)+
                }
            }

            /// Returns the binding power of the operator. Higher values have higher precedence.
            pub fn binding_power(self) -> $ty {
                match self {
                    $(Self::$op => $power,)+
                }
            }
        }

        /// An operator node.
        #[derive(Debug, Clone)]
        pub struct $name<'a>(pub TokenReference<'a>);
        impl_span!($name);

        impl $name<'_> {
            pub const TOKEN_KINDS: &'static [TokenInner<'static>] =
                &[$(TokenInner::Symbol(Symbol::$symbol),)+];

            pub fn inner(&self) -> $name_inner {
                match self.0.token.inner() {
                    TokenInner::Symbol(s) => $name_inner::from_symbol(*s).expect("Invalid operator"),
                    _ => panic!("Invalid operator"),
                }
            }
        }
    };
}

define_op!(
    BinOp(BinOpInner: (u8, u8));
    // operator     l   r   symbol  (l and r are binding power for left and right side respectively)
    Or,           ( 1,  2), Or,
    And,          ( 3,  4), And,
    Lt,           ( 5,  6), Lt,
    Gt,           ( 5,  6), Gt,
    Le,           ( 5,  6), Le,
    Ge,           ( 5,  6), Ge,
    Ne,           ( 5,  6), Ne,
    Eq,           ( 5,  6), Eq,
    BitOr,        ( 7,  8), BitOr,
    BitXor,       ( 9, 10), Tilde,
    BitAnd,       (11, 12), BitAnd,
    ShiftL,       (13, 14), ShiftL,
    ShiftR,       (13, 14), ShiftR,
    Concat,       (16, 15), Concat,
    Add,          (17, 18), Add,
    Sub,          (17, 18), Sub,
    Mul,          (19, 20), Mul,
    Div,          (19, 20), Div,
    IntDiv,       (19, 20), IntDiv,
    Mod,          (19, 20), Mod,
    // unary operators lie here
    Pow,          (23, 22), Pow,
);

define_op!(
    UnOp(UnOpInner: ((), u8));
    // operator      l   r   symbol)
    Not,          ( (), 21), Not,
    Len,          ( (), 21), Len,
    Neg,          ( (), 21), Sub,
    BitNot,       ( (), 21), Tilde,
);

/// Binary operation expression.
#[derive(Debug, Clone)]
pub struct BinOpExpr<'a> {
    pub left: Box<Expr<'a>>,
    pub op: BinOp<'a>,
    pub right: Box<Expr<'a>>,
}

impl_span!(BinOpExpr, left, right);
impl_descend!(BinOpExpr: |s, v| {
    v.visit_expr(&mut s.left);
    v.visit_expr(&mut s.right);
});

/// An unary operation expression.
#[derive(Debug, Clone)]
pub struct UnOpExpr<'a> {
    pub op: UnOp<'a>,
    pub right: Box<Expr<'a>>,
}

impl_span!(UnOpExpr, op, right);
impl_descend!(UnOpExpr: |s, v| {
    v.visit_expr(&mut s.right);
});

/// A node that stores a pair of brackets of some kind (parentheses, braces, brackets).
///
/// The first element is the opening bracket, the second the closing.
#[derive(Debug, Clone)]
// pub struct Brackets<'a>(pub TokenReference<'a>, pub TokenReference<'a>);
// impl_span!(Brackets, |s| Span::consecutive(&s.0, &s.1));
pub struct Brackets<'a> {
    pub open: TokenReference<'a>,
    pub close: TokenReference<'a>,
}
impl_span!(Brackets, open, close);

/// An expression wrapped in parentheses.
#[derive(Debug, Clone)]
pub struct ParenthesizedExpr<'a> {
    /// The brackets wrapping the expression.
    pub brackets: Brackets<'a>,
    /// The inner expression.
    pub expr: Box<Expr<'a>>,
}

impl_span!(ParenthesizedExpr, brackets);

/// A list of nodes separated with a token.
#[derive(Debug, Clone)]
pub struct Punctuated<'a, T> {
    /// A list of pairs of the node and the separator that follows it, if any.
    pub pairs: Vec<(T, Option<TokenReference<'a>>)>,
}

impl<T: HasSpan> HasSpan for Punctuated<'_, T> {
    fn span(&self) -> Span {
        if self.pairs.is_empty() {
            return Span::default();
        }

        let start = self.pairs[0].0.span();
        let last = self.pairs.last().unwrap();
        let end = last
            .1
            .as_ref()
            .map(|v| v.span())
            .unwrap_or_else(|| last.0.span());
        Span::consecutive(start, end)
    }
}

/// A punctuated list wrapped in brackets.
#[derive(Debug, Clone)]
pub struct ParenthesizedList<'a, T> {
    pub brackets: Brackets<'a>,
    pub list: Punctuated<'a, T>,
}

impl<T> HasSpan for ParenthesizedList<'_, T> {
    fn span(&self) -> Span {
        self.brackets.span()
    }
}

/// A node that represents table indexing.
///
/// Consider a table `tb`, it could be indexed either by `tb[expr]` or `tb.name`.
#[derive(Debug, Clone)]
pub enum VarField<'a> {
    /// `[expr]`
    Expr {
        /// A reference to the square brackets that enclose the key.
        brackets: Brackets<'a>,
        /// The expression that evaluates to the table key.
        key: Box<Expr<'a>>,
    },
    /// `.name`
    Name {
        /// A reference to the [`Symbol::Dot`] token.
        dot: TokenReference<'a>,
        /// The key.
        key: Name<'a>,
    },
}

impl_span!(VarField, |s| match s {
    VarField::Expr { brackets, .. } => brackets.span(),
    VarField::Name { dot, key } => Span::consecutive(&dot, &key),
});

impl_descend!(VarField: |s, v| match s {
    VarField::Expr { key, .. } => v.visit_expr(key),
    VarField::Name { key, .. } => v.visit_name(key),
});

/// A variable.
///
/// Variable could be represented either by `name` or `prefixExpr.key`.
#[derive(Debug, Clone)]
pub enum Var<'a> {
    /// A plain name (`name`).
    Name(Name<'a>),
    /// A table field (`prefixExpr.key`).
    Field(Box<PrefixExpr<'a>>, VarField<'a>),
}

impl_span!(Var, |s| match s {
    Var::Name(inner) => inner.span(),
    Var::Field(k, v) => Span::consecutive(&k, &v),
});

impl_descend!(Var: |s, v| match s {
    Var::Name(name) => v.visit_name(name),
    Var::Field(k, value) => {
        v.visit_prefix_expr(k);
        v.visit_var_field(value);
    }
});

/// A callee object.
#[derive(Debug, Clone)]
pub enum FunctionCallee<'a> {
    /// An arbitrary expression.
    Expr(Box<PrefixExpr<'a>>),
    /// A method invocation (`object:name`).
    Method {
        /// The expression to the left of the colon, used as the object.
        object: Box<PrefixExpr<'a>>,
        /// A reference to the `Symbol::Colon` token.
        colon: TokenReference<'a>,
        /// The method name.
        name: Name<'a>,
    },
}

impl_span!(FunctionCallee, |s| match s {
    FunctionCallee::Expr(inner) => inner.span(),
    FunctionCallee::Method { object, name, .. } => Span::consecutive(&object, &name),
});

impl_descend!(FunctionCallee: |s, v| match s {
    FunctionCallee::Expr(expr) => v.visit_prefix_expr(expr),
    FunctionCallee::Method { object, name, .. } => {
        v.visit_prefix_expr(object);
        v.visit_name(name);
    }
});

/// Function call arguments.
#[derive(Debug, Clone)]
pub enum FunctionArgs<'a> {
    /// A table constructor with parentheses omitted (`func {tbl}`).
    TableConstructor(TableConstructor<'a>),
    /// A string literal with parentheses omitted (`func "string"`).
    StringLit(StringLit<'a>),
    /// The usual call syntax (`func(arg1, arg2, ...)`).
    ParenthesizedList(ParenthesizedList<'a, Box<Expr<'a>>>),
}

impl_span!(FunctionArgs, |s| match s {
    FunctionArgs::TableConstructor(inner) => inner.span(),
    FunctionArgs::StringLit(inner) => inner.span(),
    FunctionArgs::ParenthesizedList(inner) => inner.span(),
});

impl_descend!(FunctionArgs: |s, v| match s {
    FunctionArgs::TableConstructor(tcons) => v.visit_table_constructor(tcons),
    FunctionArgs::StringLit(string_lit) => v.visit_string_lit(string_lit),
    FunctionArgs::ParenthesizedList(list) => for (item, _) in list.list.pairs.iter_mut() {
        v.visit_expr(item);
    }
});

/// A function call.
#[derive(Debug, Clone)]
pub struct FunctionCall<'a> {
    pub callee: FunctionCallee<'a>,
    pub args: FunctionArgs<'a>,
}

impl_span!(FunctionCall, callee, args);

impl_descend!(FunctionCall: |s, v| {
    v.visit_callee(&mut s.callee);
    v.visit_args(&mut s.args);
});

/// A prefix expression (an expression that can be used as a callee).
#[derive(Debug, Clone)]
pub enum PrefixExpr<'a> {
    Parenthesized(ParenthesizedExpr<'a>),
    Var(Var<'a>),
    Call(FunctionCall<'a>),
}

impl_span!(PrefixExpr, |s| match s {
    PrefixExpr::Parenthesized(inner) => inner.span(),
    PrefixExpr::Var(inner) => inner.span(),
    PrefixExpr::Call(inner) => inner.span(),
});

impl_descend!(PrefixExpr: |s, v| match s {
    PrefixExpr::Parenthesized(ParenthesizedExpr { expr, .. }) => v.visit_expr(expr),
    PrefixExpr::Var(var) => v.visit_var(var),
    PrefixExpr::Call(call) => v.visit_function_call(call),
});

/// An expression.
#[derive(Debug, Clone)]
pub enum Expr<'a> {
    Nil(NilLit<'a>),
    Boolean(BooleanLit<'a>),
    Number(NumberLit<'a>),
    String(StringLit<'a>),
    Vararg(VarArgs<'a>),
    UnOp(UnOpExpr<'a>),
    BinOp(BinOpExpr<'a>),
    TableConstructor(TableConstructor<'a>),
    Prefix(PrefixExpr<'a>),
    Function(FunctionExpr<'a>),
}

impl_span!(Expr, |s| match s {
    Expr::Nil(inner) => inner.span(),
    Expr::Boolean(inner) => inner.span(),
    Expr::Number(inner) => inner.span(),
    Expr::String(inner) => inner.span(),
    Expr::Vararg(inner) => inner.span(),
    Expr::UnOp(inner) => inner.span(),
    Expr::BinOp(inner) => inner.span(),
    Expr::TableConstructor(inner) => inner.span(),
    Expr::Prefix(inner) => inner.span(),
    Expr::Function(inner) => inner.span(),
});

impl_descend!(Expr: |s, v| match s {
    Expr::Nil(nil_lit) => v.visit_nil_lit(nil_lit),
    Expr::Boolean(boolean_lit) => v.visit_boolean_lit(boolean_lit),
    Expr::Number(number_lit) => v.visit_number_lit(number_lit),
    Expr::String(string_lit) => v.visit_string_lit(string_lit),
    Expr::Vararg(vararg) => v.visit_vararg(vararg),
    Expr::UnOp(un_op) => v.visit_un_op(un_op),
    Expr::BinOp(bin_op) => v.visit_bin_op(bin_op),
    Expr::TableConstructor(tcons) => v.visit_table_constructor(tcons),
    Expr::Prefix(prefix_expr) => v.visit_prefix_expr(prefix_expr),
    Expr::Function(function) => v.visit_function_expr(function),
});

/// A table constructor.
#[derive(Debug, Clone)]
pub struct TableConstructor<'a> {
    /// The braces (`{}`).
    pub brackets: Brackets<'a>,
    pub fields: Vec<TableField<'a>>,
}

impl_span!(TableConstructor, brackets);

impl_descend!(TableConstructor: |s, v| for item in s.fields.iter_mut() {
    v.visit_table_field(item);
});

/// A table key.
#[derive(Debug, Clone)]
pub enum TableKey<'a> {
    /// An arbitrary expression enclosed in square brackets.
    Expr {
        brackets: Brackets<'a>,
        key: Box<Expr<'a>>,
    },
    /// A plain name.
    Name { key: Name<'a> },
}

impl_span!(TableKey, |s| match s {
    TableKey::Expr { brackets, .. } => brackets.span(),
    TableKey::Name { key } => key.span(),
});

impl_descend!(TableKey: |s, v| match s {
    TableKey::Expr { key, .. } => v.visit_expr(key),
    TableKey::Name { key } => v.visit_name(key),
});

/// A table field.
#[derive(Debug, Clone)]
pub struct TableField<'a> {
    /// An explicit table key and a reference to the [`Symbol::Assign`] token.
    pub key: Option<(TableKey<'a>, TokenReference<'a>)>,
    /// The value stored in the table.
    pub value: Box<Expr<'a>>,
    /// A [`Symbol::Comma`] or [`Symbol::SemiColon`] that may follow the field.
    pub separator: Option<TokenReference<'a>>,
}

impl_span!(TableField, |s| {
    let start = s
        .key
        .as_ref()
        .map(|v| v.0.span())
        .unwrap_or_else(|| s.value.span());
    let end = s
        .separator
        .as_ref()
        .map(|v| v.span())
        .unwrap_or_else(|| s.value.span());
    Span::consecutive(start, end)
});

impl_descend!(TableField: |s, v| {
    if let Some((ref mut key, _)) = s.key {
        v.visit_table_key(key);
    }

    v.visit_expr(&mut s.value);
});

/// A block, which is a list of statements.
#[derive(Debug, Clone)]
pub struct Block<'a> {
    pub statements: Vec<Statement<'a>>,
}

impl_span!(Block, |s| {
    if s.statements.is_empty() {
        return Span::default();
    }
    Span::consecutive(&s.statements[0], s.statements.last().unwrap())
});

impl_descend!(Block: |s, v| for stmt in s.statements.iter_mut() {
    v.visit_stmt(stmt);
});

/// A statement.
#[derive(Debug, Clone)]
pub enum Statement<'a> {
    Empty(EmptyStat<'a>),
    Block(BlockStat<'a>),
    Return(ReturnStat<'a>),
    Break(BreakStat<'a>),
    Assignment(AssignmentStat<'a>),
    FunctionCall(FunctionCall<'a>),
    While(WhileStat<'a>),
    For(ForStat<'a>),
    Repeat(RepeatStat<'a>),
    LocalDeclaration(LocalDeclarationStat<'a>),
    FunctionDeclaration(FunctionDeclarationStat<'a>),
    Label(LabelStat<'a>),
    Goto(GotoStat<'a>),
    If(IfStat<'a>),
}

impl_span!(Statement, |s| match s {
    Statement::Empty(inner) => inner.span(),
    Statement::Block(inner) => inner.span(),
    Statement::Return(inner) => inner.span(),
    Statement::Break(inner) => inner.span(),
    Statement::Assignment(inner) => inner.span(),
    Statement::FunctionCall(inner) => inner.span(),
    Statement::While(inner) => inner.span(),
    Statement::For(inner) => inner.span(),
    Statement::Repeat(inner) => inner.span(),
    Statement::LocalDeclaration(inner) => inner.span(),
    Statement::FunctionDeclaration(inner) => inner.span(),
    Statement::Label(inner) => inner.span(),
    Statement::Goto(inner) => inner.span(),
    Statement::If(inner) => inner.span(),
});

impl_descend!(Statement: |s, v| match s {
    Statement::Empty(stmt) => v.visit_empty_stmt(stmt),
    Statement::Block(BlockStat { block, .. }) => v.visit_block(block),
    Statement::Return(stmt) => v.visit_return_stmt(stmt),
    Statement::Break(stmt) => v.visit_break_stmt(stmt),
    Statement::Assignment(stmt) => v.visit_assignment_stmt(stmt),
    Statement::FunctionCall(stmt) => v.visit_function_call(stmt),
    Statement::While(stmt) => v.visit_while_stmt(stmt),
    Statement::For(stmt) => v.visit_for_stmt(stmt),
    Statement::Repeat(stmt) => v.visit_repeat_stmt(stmt),
    Statement::LocalDeclaration(stmt) => v.visit_local_decl(stmt),
    Statement::FunctionDeclaration(stmt) => v.visit_function_decl(stmt),
    Statement::Label(stmt) => v.visit_label_stmt(stmt),
    Statement::Goto(stmt) => v.visit_goto_stmt(stmt),
    Statement::If(stmt) => v.visit_if_stmt(stmt),
});

/// A no-op statement `;`.
#[derive(Debug, Clone)]
pub struct EmptyStat<'a>(
    /// A reference to the [`Symbol::SemiColon`] token.
    pub TokenReference<'a>,
);
impl_span!(EmptyStat);

/// A block statement (`do ... end`).
#[derive(Debug, Clone)]
pub struct BlockStat<'a> {
    /// A reference to the [`Symbol::Do`] token.
    pub do_: TokenReference<'a>,
    /// The contents of the block.
    pub block: Box<Block<'a>>,
    /// A reference to the [`Symbol::End`] token.
    pub end: TokenReference<'a>,
}

impl_span!(BlockStat, do_, end);

/// A return statement.
#[derive(Debug, Clone)]
pub struct ReturnStat<'a> {
    /// A reference to the [`Symbol::Return`] token.
    pub return_: TokenReference<'a>,
    /// A list of returned expressions.
    pub exprs: Punctuated<'a, Box<Expr<'a>>>,
    /// The semicolon that may follow the return statement.
    pub semi: Option<TokenReference<'a>>,
}

impl_span!(ReturnStat, |s| {
    let end = s
        .semi
        .as_ref()
        .map(|v| v.span())
        .unwrap_or_else(|| s.exprs.span());
    Span::consecutive(&s.return_, end)
});

impl_descend!(ReturnStat: |s, v| for (item, _) in s.exprs.pairs.iter_mut() {
    v.visit_expr(item);
});

/// A break statement.
#[derive(Debug, Clone)]
pub struct BreakStat<'a>(
    /// A reference to the [`Symbol::Break`] token.
    pub TokenReference<'a>,
);
impl_span!(BreakStat);

/// An assignment statement.
#[derive(Debug, Clone)]
pub struct AssignmentStat<'a> {
    /// The variables to assign to.
    pub vars: Punctuated<'a, Var<'a>>,
    /// A reference to the [`Symbol::Assign`] token.
    pub assign: TokenReference<'a>,
    /// The expressions to assign.
    pub exprs: Punctuated<'a, Box<Expr<'a>>>,
}

impl_span!(AssignmentStat, vars, exprs);

impl_descend!(AssignmentStat: |s, v| {
    for (item, _) in &mut s.vars.pairs {
        v.visit_var(item);
    }

    for (item, _) in &mut s.exprs.pairs {
        v.visit_expr(item);
    }
});

/// A while statement.
#[derive(Debug, Clone)]
pub struct WhileStat<'a> {
    /// A reference to the [`Symbol::While`] token.
    pub while_: TokenReference<'a>,
    /// The loop condition.
    pub condition: Box<Expr<'a>>,
    /// A reference to the [`Symbol::Do`] token.
    pub do_: TokenReference<'a>,
    /// The loop body.
    pub block: Box<Block<'a>>,
    /// A reference to the [`Symbol::End`] token.
    pub end: TokenReference<'a>,
}

impl_span!(WhileStat, while_, end);

impl_descend!(WhileStat: |s, v| {
    v.visit_expr(&mut s.condition);
    v.visit_block(&mut s.block);
});

/// A for statement.
#[derive(Debug, Clone)]
pub enum ForStat<'a> {
    Generic(GenericFor<'a>),
    Numerical(NumericalFor<'a>),
}

impl_span!(ForStat, |s| match s {
    ForStat::Generic(inner) => inner.span(),
    ForStat::Numerical(inner) => inner.span(),
});

impl_descend!(ForStat: |s, v| match s {
    ForStat::Generic(inner) => v.visit_generic_for(inner),
    ForStat::Numerical(inner) => v.visit_numerical_for(inner),
});

/// A generic for loop:
///
/// ```lua
/// for a, b in iter, state, init do
///   ...
/// end
/// ```
#[derive(Debug, Clone)]
pub struct GenericFor<'a> {
    /// A reference to the [`Symbol::For`] token.
    pub for_: TokenReference<'a>,
    /// The loop variable names.
    pub names: Punctuated<'a, Name<'a>>,
    /// A reference to the [`Symbol::In`] token.
    pub in_: TokenReference<'a>,
    /// The iterator expressions.
    pub exprs: Punctuated<'a, Box<Expr<'a>>>,
    /// A reference to the [`Symbol::Do`] token.
    pub do_: TokenReference<'a>,
    /// The loop body.
    pub block: Box<Block<'a>>,
    /// A reference to the [`Symbol::End`] token.
    pub end: TokenReference<'a>,
}

impl_span!(GenericFor, for_, end);

impl_descend!(GenericFor: |s, v| {
    for (item, _) in &mut s.names.pairs {
        v.visit_name(item);
    }

    for (item, _) in &mut s.exprs.pairs {
        v.visit_expr(item);
    }

    v.visit_block(&mut s.block);
});

/// A numerical for loop:
///
/// ```lua
/// for name = from, to, step do
///   ...
/// end
/// ```
#[derive(Debug, Clone)]
pub struct NumericalFor<'a> {
    /// A reference to the [`Symbol::For`] token.
    pub for_: TokenReference<'a>,
    /// The loop variable name.
    pub name: Name<'a>,
    /// A reference to the [`Symbol::Assign`] token.
    pub assign: TokenReference<'a>,
    /// The initial value.
    pub from: Box<Expr<'a>>,
    /// A reference to the [`Symbol::Comma`] token that follows the initial value expression.
    pub comma: TokenReference<'a>,
    /// The end value.
    pub to: Box<Expr<'a>>,
    /// A reference to the [`Symbol::Comma`] token that follows the end value expression,
    /// as well as the expression that evaluates to the increment step.
    pub step: Option<(TokenReference<'a>, Box<Expr<'a>>)>,
    /// A reference to the [`Symbol::Do`] token.
    pub do_: TokenReference<'a>,
    /// The body loop.
    pub block: Box<Block<'a>>,
    /// A reference to the [`Symbol::End`] token.
    pub end: TokenReference<'a>,
}

impl_span!(NumericalFor, for_, end);

impl_descend!(NumericalFor: |s, v| {
    v.visit_name(&mut s.name);
    v.visit_expr(&mut s.from);
    v.visit_expr(&mut s.to);

    if let Some((_, ref mut expr)) = s.step {
        v.visit_expr(expr);
    }

    v.visit_block(&mut s.block);
});

/// A repeat-until loop statement.
#[derive(Debug, Clone)]
pub struct RepeatStat<'a> {
    /// A reference to the [`Symbol::Repeat`] token.
    pub repeat: TokenReference<'a>,
    /// The loop body.
    pub block: Box<Block<'a>>,
    /// A reference to the [`Symbol::Until`] token.
    pub until: TokenReference<'a>,
    /// The loop termination condition.
    pub condition: Expr<'a>,
}

impl_span!(RepeatStat, repeat, condition);

impl_descend!(RepeatStat: |s, v| {
    v.visit_block(&mut s.block);
    v.visit_expr(&mut s.condition);
});

/// A local variable declaration statement.
#[derive(Debug, Clone)]
pub struct LocalDeclarationStat<'a> {
    /// A reference to the [`Symbol::Local`] token.
    pub local: TokenReference<'a>,
    /// The names of the declared local variables.
    pub names: Punctuated<'a, Name<'a>>,
    /// The values the variables are initialized with.
    pub definition: Option<LocalDefinition<'a>>,
}

impl_span!(LocalDeclarationStat, |s| {
    let end = s
        .definition
        .as_ref()
        .map(|v| v.span())
        .unwrap_or_else(|| s.names.span());
    Span::consecutive(&s.local, end)
});

impl_descend!(LocalDeclarationStat: |s, v| {
    for (item, _) in &mut s.names.pairs {
        v.visit_name(item);
    }

    if let Some(ref mut def) = s.definition {
        for (item, _) in &mut def.exprs.pairs {
            v.visit_expr(item);
        }
    }
});

/// A local variable initialization.
#[derive(Debug, Clone)]
pub struct LocalDefinition<'a> {
    /// A reference to the [`Symbol::Assign`] token.
    pub assign: TokenReference<'a>,
    /// A punctuated list of initializer expressions.
    pub exprs: Punctuated<'a, Box<Expr<'a>>>,
}

impl_span!(LocalDefinition, assign, exprs);

/// A function declaration statement.
#[derive(Debug, Clone)]
pub enum FunctionDeclarationStat<'a> {
    /// A local function declaration.
    Local {
        /// A reference to the [`Symbol::Local`] token.
        local: TokenReference<'a>,
        /// A reference to the [`Symbol::Function`] token.
        function: TokenReference<'a>,
        /// The function name.
        name: Name<'a>,
        /// The function body.
        body: FunctionBody<'a>,
    },
    /// A non-local function declaration.
    Nonlocal {
        /// A reference to the [`Symbol::Function`] token.
        function: TokenReference<'a>,
        /// The function name.
        name: FunctionName<'a>,
        /// The function body.
        body: FunctionBody<'a>,
    },
}

impl_span!(FunctionDeclarationStat, |s| match s {
    FunctionDeclarationStat::Local { local, body, .. } => Span::consecutive(&local, &body),
    FunctionDeclarationStat::Nonlocal { function, body, .. } => Span::consecutive(&function, &body),
});

impl_descend!(FunctionDeclarationStat: |s, v| match s {
    FunctionDeclarationStat::Local { name, body, .. } => {
        v.visit_name(name);
        v.visit_function_body(body);
    }
    FunctionDeclarationStat::Nonlocal { name, body, .. } => {
        name.descend_mut(v);
        v.visit_function_body(body);
    }
});

/// A function body.
#[derive(Debug, Clone)]
pub struct FunctionBody<'a> {
    /// A parenthesized list of function parameters, excluding the vararg specifier (`...`).
    ///
    /// If the function has a vararg specifier, the comma that precedes it will be stored in the
    /// last name-token pair.
    pub params: ParenthesizedList<'a, Name<'a>>,
    /// The vararg specifier.
    pub vararg: Option<VarArgs<'a>>,
    /// The actual contents of the function.
    pub block: Box<Block<'a>>,
    /// A reference to the [`Symbol::End`] token.
    pub end: TokenReference<'a>,
}

impl_span!(FunctionBody, params, end);

impl_descend!(FunctionBody: |s, v| {
    for (item, _) in &mut s.params.list.pairs {
        v.visit_name(item);
    }

    if let Some(ref mut vararg) = s.vararg {
        v.visit_vararg(vararg);
    }

    v.visit_block(&mut s.block);
});

/// A non-local function name.
#[derive(Debug, Clone)]
pub enum FunctionName<'a> {
    /// A plain name (`function name(...) ... end`).
    PlainName(Name<'a>),
    /// A table field (`function tbl.field.subfield(...) ... end`).
    Indexed(Punctuated<'a, Name<'a>>),
    /// A table method (`function tbl.field.subfield:method(...) ... end`).
    Method {
        /// The method receiver (the value preceding the colon).
        receiver: Punctuated<'a, Name<'a>>,
        /// A reference to the [`Symbol::Colon`] token.
        colon: TokenReference<'a>,
        /// The method name.
        method: Name<'a>,
    },
}

impl_descend!(FunctionName: |s, v| match s {
    FunctionName::PlainName(name) => v.visit_name(name),
    FunctionName::Indexed(p) => for (item, _) in &mut p.pairs {
        v.visit_name(item);
    }
    FunctionName::Method { receiver, method, .. } => {
        for (item, _) in &mut receiver.pairs {
            v.visit_name(item);
        }

        v.visit_name(method);
    }
});

/// An anonymous function expression.
#[derive(Debug, Clone)]
pub struct FunctionExpr<'a> {
    /// A reference to the [`Symbol::Function`] token.
    pub function: TokenReference<'a>,
    /// The function body.
    pub body: FunctionBody<'a>,
}

impl_span!(FunctionExpr, function, body);
impl_descend!(FunctionExpr: |s, v| v.visit_function_body(&mut s.body));

/// A label statement.
#[derive(Debug, Clone)]
pub struct LabelStat<'a> {
    /// A reference to the preceding [`Symbol::DoubleColon`] token.
    pub preceding: TokenReference<'a>,
    /// The label name.
    pub name: Name<'a>,
    /// A reference to the following [`Symbol::DoubleColon`]token.
    pub following: TokenReference<'a>,
}

impl_span!(LabelStat, preceding, following);
impl_descend!(LabelStat: |s, v| v.visit_name(&mut s.name));

/// A goto statement.
#[derive(Debug, Clone)]
pub struct GotoStat<'a> {
    /// A reference to the [`Symbol::Goto`] token.
    pub goto: TokenReference<'a>,
    /// The label name.
    pub label: Name<'a>,
}

impl_span!(GotoStat, goto, label);
impl_descend!(GotoStat: |s, v| v.visit_name(&mut s.label));

/// An if statement.
#[derive(Debug, Clone)]
pub struct IfStat<'a> {
    /// A reference to the [`Symbol::If`] token.
    pub if_: TokenReference<'a>,
    /// The condition expression.
    pub condition: Expr<'a>,
    /// A reference to the [`Symbol::Then`] token.
    pub then: TokenReference<'a>,
    /// The body of the main branch of the conditional.
    pub block: Box<Block<'a>>,
    /// A list of `elseif` branches.
    pub elseifs: Vec<ElseIf<'a>>,
    /// An `else` branch.
    pub else_: Option<Else<'a>>,
    /// A reference to the [`Symbol::End`] token.
    pub end: TokenReference<'a>,
}

impl_span!(IfStat, if_, end);

impl_descend!(IfStat: |s, v| {
    v.visit_expr(&mut s.condition);
    v.visit_block(&mut s.block);

    for else_if in &mut s.elseifs {
        else_if.descend_mut(v);
    }

    if let Some(ref mut else_) = s.else_ {
        else_.descend_mut(v);
    }
});

/// An `elseif` branch.
#[derive(Debug, Clone)]
pub struct ElseIf<'a> {
    /// A reference to the [`Symbol::ElseIf`] token.
    pub elseif: TokenReference<'a>,
    /// The branch condition.
    pub condition: Expr<'a>,
    /// A reference to the [`Symbol::Then`] token.
    pub then: TokenReference<'a>,
    /// The body of the branch.
    pub block: Block<'a>,
}

impl_span!(ElseIf, elseif, block);

impl_descend!(ElseIf: |s, v| {
    v.visit_expr(&mut s.condition);
    v.visit_block(&mut s.block);
});

/// An `else` branch.
#[derive(Debug, Clone)]
pub struct Else<'a> {
    /// A reference to the [`Symbol::Else`] token.
    pub else_: TokenReference<'a>,
    /// The body of the branch.
    pub block: Block<'a>,
}

impl_span!(Else, else_, block);

impl_descend!(Else: |s, v| v.visit_block(&mut s.block));
