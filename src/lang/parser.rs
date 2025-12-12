use std::borrow::Cow;
use std::fmt;
use std::iter::Peekable;

// use crate::debug_println;

use super::ast::*;
use super::lex::{LexError, Lexer};
use super::span::{HasSpan, Span};
use super::token::{Symbol, Token, TokenInner};

#[derive(Debug)]
pub enum ParserError<'a> {
    /// An error that occured in the lexer.
    LexerError(LexError<'a>),
    /// Expected one of X, Y, or Z, found A.
    UnexpectedToken {
        expected: Vec<Cow<'a, str>>,
        found: TokenReference<'a>,
    },
    /// Expected variable, found a function call / a parenthesized expression.
    VarExpected { expr: PrefixExpr<'a> },
    /// Expected a statement, found a parenthesized expression.
    StatementExpected { expr: ParenthesizedExpr<'a> },
    /// The `break` statement is not enclosed in any loop.
    BreakOutsideLoop { stat: BreakStat<'a> },
}

impl fmt::Display for ParserError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::LexerError(e) => e.to_string(),
            Self::UnexpectedToken { expected, found } => format!(
                "expected {}, found {}",
                format_expected_list(expected),
                found.token.inner()
            ),
            Self::VarExpected { expr } => format!(
                "expected a variable, found {}",
                match expr {
                    PrefixExpr::Parenthesized(_) => "a parenthesized expression",
                    PrefixExpr::Call(_) => "a function call",
                    _ => unreachable!(),
                }
            ),
            Self::StatementExpected { .. } => {
                "expected a statement, found a parenthesized expression".to_owned()
            }
            Self::BreakOutsideLoop { .. } => {
                "the break statement is not enclosed in any loop".to_owned()
            }
        };

        write!(f, "{}", s)
    }
}

impl std::error::Error for ParserError<'static> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self {
            Self::LexerError(e) => Some(e),
            _ => None,
        }
    }
}

fn format_expected_list<'a>(expected: &[Cow<'a, str>]) -> String {
    match expected.len() {
        0 => "nothing".to_owned(),
        1 => expected[0].to_string(),
        2 => format!("{} or {}", expected[0], expected[1]),
        _ => {
            let mut tokens = expected
                .iter()
                .map(|kind| kind.to_string())
                .collect::<Vec<_>>();

            tokens.sort_unstable();

            format!(
                "one of {}, or {}",
                tokens[..(tokens.len() - 1)].join(", "),
                tokens[tokens.len() - 1],
            )
        }
    }
}

impl HasSpan for ParserError<'_> {
    fn span(&self) -> Span {
        match self {
            Self::LexerError(e) => e.span(),
            Self::UnexpectedToken { found, .. } => found.span(),
            Self::VarExpected { expr } => expr.span(),
            Self::StatementExpected { expr } => expr.span(),
            Self::BreakOutsideLoop { stat } => stat.span(),
        }
    }
}

macro_rules! lookahead {
    ($s:ident { $($expect:expr => $expr:expr,)+ @default => $catch:expr,  }) => ({
        match $s.lexer.peek() {
            $(Some(Ok(t)) if $expect.matches(t.token.inner()) => $expr,)+
            _ => $catch,
        }
    });

    ($s:ident { $($expect:expr => $expr:expr,)+ }) => ({
        let expected = || {
            vec![$($expect.description(),)+].into_iter().flatten().collect()
        };

        match $s.lexer.peek() {
            $(Some(Ok(t)) if $expect.matches(t.token.inner()) => $expr,)+
            Some(Ok(t)) => return Err(ParserError::UnexpectedToken {
                expected: expected(),
                found: t.clone(),
            }),
            Some(Err(e)) => return Err(ParserError::LexerError(e.clone())),
            None => panic!("lookahead called after reaching end of file"),
        }
    })
}

/// Lexer which skips whitespace and comment tokens, giving TokenReference
#[derive(Debug)]
struct RefLexer<'a> {
    lexer: Peekable<Lexer<'a>>,
    saved: Option<Token<'a>>,
    leading_trivials: Vec<Token<'a>>,
    trailing_trivials: Vec<Token<'a>>,
}

impl<'a> RefLexer<'a> {
    fn new(lexer: Lexer<'a>) -> RefLexer<'a> {
        RefLexer {
            lexer: lexer.peekable(),
            saved: None,
            leading_trivials: Vec::new(),
            trailing_trivials: Vec::new(),
        }
    }
}

impl<'a> Iterator for RefLexer<'a> {
    type Item = Result<TokenReference<'a>, LexError<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        let token = loop {
            let saved = self.saved.take().map(Ok).into_iter();
            let next = saved.chain(&mut self.lexer).next()?;
            match next {
                Ok(t) if t.inner().is_trivial() => {
                    self.leading_trivials.push(t);
                }
                Ok(t) => break t,
                Err(e) => return Some(Err(e)),
            }
        };

        loop {
            match self.lexer.peek() {
                Some(Ok(t)) if t.inner().is_trivial() => self
                    .trailing_trivials
                    .push(self.lexer.next().unwrap().unwrap()),
                Some(Ok(_)) => {
                    self.saved = Some(self.lexer.next().unwrap().unwrap());
                    break;
                }
                _ => break,
            }
        }

        Some(Ok(TokenReference {
            leading_trivials: self.leading_trivials.drain(..).collect(),
            token,
            trailing_trivials: self.trailing_trivials.drain(..).collect(),
        }))
    }
}

trait Expect<'a> {
    fn matches(&self, token: &TokenInner) -> bool;
    fn description(&self) -> Vec<Cow<'a, str>>;
}

impl<'a> Expect<'a> for &'a [TokenInner<'a>] {
    fn matches(&self, token: &TokenInner) -> bool {
        self.contains(&token)
    }

    fn description(&self) -> Vec<Cow<'a, str>> {
        self.iter().map(|x| format!("{x}").into()).collect()
    }
}

impl<'a> Expect<'a> for Symbol {
    fn matches(&self, token: &TokenInner) -> bool {
        if let TokenInner::Symbol(s) = token {
            s == self
        } else {
            false
        }
    }

    fn description(&self) -> Vec<Cow<'a, str>> {
        vec![self.as_str().into()]
    }
}

impl<'a> Expect<'a> for &'_ [Symbol] {
    fn matches(&self, token: &TokenInner) -> bool {
        if let TokenInner::Symbol(symbol) = token {
            self.contains(symbol)
        } else {
            false
        }
    }

    fn description(&self) -> Vec<Cow<'a, str>> {
        self.iter().map(|x| x.as_str().into()).collect()
    }
}

struct NumberPredicate;
impl<'a> Expect<'a> for NumberPredicate {
    fn matches(&self, token: &TokenInner) -> bool {
        matches!(token, TokenInner::Number(_))
    }

    fn description(&self) -> Vec<Cow<'a, str>> {
        vec!["Number".into()]
    }
}

struct IdentifierPredicate;
impl<'a> Expect<'a> for IdentifierPredicate {
    fn matches(&self, token: &TokenInner) -> bool {
        matches!(token, TokenInner::Identifier(_))
    }

    fn description(&self) -> Vec<Cow<'a, str>> {
        vec!["Identifier".into()]
    }
}

struct StringPredicate;
impl<'a> Expect<'a> for StringPredicate {
    fn matches(&self, token: &TokenInner) -> bool {
        matches!(token, TokenInner::String { .. })
    }

    fn description(&self) -> Vec<Cow<'a, str>> {
        vec!["String".into()]
    }
}

struct EOFPredicate;
impl<'a> Expect<'a> for EOFPredicate {
    fn matches(&self, token: &TokenInner) -> bool {
        matches!(token, TokenInner::EOF)
    }

    fn description(&self) -> Vec<Cow<'a, str>> {
        vec!["EOF".into()]
    }
}

/// The parser.
#[derive(Debug)]
pub struct Parser<'a> {
    lexer: Peekable<RefLexer<'a>>,
    is_inside_loop: bool,
}

impl<'a> Parser<'a> {
    const BLOCK_TERMINATORS: &'static [TokenInner<'static>] = &[
        TokenInner::Symbol(Symbol::End),
        TokenInner::Symbol(Symbol::Until),
        TokenInner::Symbol(Symbol::Else),
        TokenInner::Symbol(Symbol::ElseIf),
        TokenInner::EOF,
    ];

    /// Creates a new parser from the given lexer instance.
    pub fn new(lexer: Lexer<'a>) -> Parser<'a> {
        Parser {
            lexer: RefLexer::new(lexer).peekable(),
            is_inside_loop: false,
        }
    }

    pub fn chunk(&mut self) -> Result<Block<'a>, ParserError<'a>> {
        let block = self.block()?;
        self.expect(EOFPredicate)?;
        Ok(block)
    }

    fn expect(
        &mut self,
        variants: impl Expect<'a> + 'a,
    ) -> Result<TokenReference<'a>, ParserError<'a>> {
        match self.lexer.next() {
            Some(Ok(t)) if variants.matches(t.token.inner()) => Ok(t),
            Some(Ok(t)) => Err(ParserError::UnexpectedToken {
                expected: variants.description(),
                found: t,
            }),
            Some(Err(e)) => Err(ParserError::LexerError(e)),
            // This is fault of parser implementation, not by caller, so just panic
            None => panic!("expect called after reaching EOF"),
        }
    }

    fn number(&mut self) -> Result<NumberLit<'a>, ParserError<'a>> {
        self.expect(NumberPredicate).map(NumberLit)
    }

    fn nil(&mut self) -> Result<NilLit<'a>, ParserError<'a>> {
        self.expect(Symbol::Nil).map(NilLit)
    }

    fn boolean(&mut self) -> Result<BooleanLit<'a>, ParserError<'a>> {
        self.expect(BooleanLit::TOKEN_KINDS).map(BooleanLit)
    }

    fn string(&mut self) -> Result<StringLit<'a>, ParserError<'a>> {
        self.expect(StringPredicate).map(StringLit)
    }

    fn name(&mut self) -> Result<Name<'a>, ParserError<'a>> {
        self.expect(IdentifierPredicate).map(Name)
    }

    fn unop(&mut self) -> Result<UnOp<'a>, ParserError<'a>> {
        self.expect(UnOp::TOKEN_KINDS).map(UnOp)
    }

    fn binop(&mut self) -> Result<BinOp<'a>, ParserError<'a>> {
        self.expect(BinOp::TOKEN_KINDS).map(BinOp)
    }

    fn peek_binop(&mut self) -> Option<BinOpInner> {
        let t = self.lexer.peek()?.as_ref().ok()?;
        match t.token.inner() {
            TokenInner::Symbol(s) => BinOpInner::from_symbol(*s),
            _ => None,
        }
    }

    fn var_field(&mut self) -> Result<VarField<'a>, ParserError<'a>> {
        lookahead!(self {
            Symbol::Dot => {
                let dot = self.expect(Symbol::Dot)?;
                let key = self.name()?;
                Ok(VarField::Name { dot, key })
            },
            Symbol::LBracket => {
                let open = self.expect(Symbol::LBracket)?;
                let key = Box::new(self.expr()?);
                let close = self.expect(Symbol::RBracket)?;
                Ok(VarField::Expr { brackets: Brackets { open, close }, key })
            },
        })
    }

    fn expr(&mut self) -> Result<Expr<'a>, ParserError<'a>> {
        self.expr_rec(0)
    }

    fn expr_rec(&mut self, min_bp: u8) -> Result<Expr<'a>, ParserError<'a>> {
        let left = lookahead!(self {
            Symbol::Nil => Expr::Nil(self.nil()?),
            BooleanLit::TOKEN_KINDS => Expr::Boolean(self.boolean()?),
            NumberPredicate => Expr::Number(self.number()?),
            StringPredicate => Expr::String(self.string()?),
            Symbol::Dots => Expr::Vararg(self.vararg()?),
            Symbol::LBrace => Expr::TableConstructor(self.table_constructor()?),
            IdentifierPredicate => Expr::Prefix(self.prefix_expr()?),
            Symbol::RBracket => Expr::Prefix(self.prefix_expr()?),
            Symbol::Function => Expr::Function(self.function_expr()?),
            UnOp::TOKEN_KINDS => {
                let op = self.unop()?;
                let ((), r_bp) = op.inner().binding_power();
                let right = self.expr_rec(r_bp)?;
                Expr::UnOp(UnOpExpr {
                    op, right: Box::new(right)
                })
            },
        });

        self.expr_rec_right(left, min_bp)
    }

    fn expr_rec_right(
        &mut self,
        mut left: Expr<'a>,
        min_bp: u8,
    ) -> Result<Expr<'a>, ParserError<'a>> {
        while let Some(op_inner) = self.peek_binop() {
            let (l_bp, r_bp) = op_inner.binding_power();
            if l_bp < min_bp {
                break;
            }
            let op = self.binop()?;
            let right = self.expr_rec(r_bp)?;
            left = Expr::BinOp(BinOpExpr {
                left: Box::new(left),
                op,
                right: Box::new(right),
            });
        }

        Ok(left)
    }

    fn prefix_expr(&mut self) -> Result<PrefixExpr<'a>, ParserError<'a>> {
        let left = lookahead!(self {
            Symbol::LParen => PrefixExpr::Parenthesized(self.parenthesized_expr()?),
            IdentifierPredicate => PrefixExpr::Var(Var::Name(self.name()?)),
        });

        self.prefix_expr_right(left)
    }

    fn prefix_expr_right(
        &mut self,
        mut left: PrefixExpr<'a>,
    ) -> Result<PrefixExpr<'a>, ParserError<'a>> {
        loop {
            lookahead!(self {
                &[Symbol::LBracket, Symbol::Dot][..] => {
                    let field = self.var_field()?;
                    left = PrefixExpr::Var(Var::Field(Box::new(left), field));
                },
                &[Symbol::LBrace, Symbol::LParen, Symbol::Colon][..] => left = PrefixExpr::Call(self.function_call(left)?),
                StringPredicate => left = PrefixExpr::Call(self.function_call(left)?),
                @default => break,
            });
        }

        Ok(left)
    }

    fn parenthesized_expr(&mut self) -> Result<ParenthesizedExpr<'a>, ParserError<'a>> {
        let open = self.expect(Symbol::LParen)?;
        let expr = self.expr()?;
        let close = self.expect(Symbol::RParen)?;
        Ok(ParenthesizedExpr {
            brackets: Brackets { open, close },
            expr: Box::new(expr),
        })
    }

    fn punctuated<T, P>(
        &mut self,
        sep: impl Expect<'a> + Clone + 'a,
        mut f: P,
    ) -> Result<Punctuated<'a, T>, ParserError<'a>>
    where
        P: FnMut(&mut Self) -> Result<T, ParserError<'a>>,
    {
        let mut pairs = Vec::new();
        let first = f(self)?;
        pairs.push((first, None));
        loop {
            lookahead!(self {
                &sep => {
                    let separator = self.expect(sep.clone())?;
                    pairs.last_mut().unwrap().1.replace(separator);
                    pairs.push((f(self)?, None));
                },
                @default => break,
            });
        }

        Ok(Punctuated { pairs })
    }

    fn parenthesized_list<T, F>(
        &mut self,
        f: F,
    ) -> Result<ParenthesizedList<'a, T>, ParserError<'a>>
    where
        F: FnMut(&mut Self) -> Result<T, ParserError<'a>>,
    {
        let open = self.expect(Symbol::LParen)?;
        let list = lookahead!(self {
            Symbol::RParen => Punctuated { pairs: Vec::new() },
            @default => self.punctuated(Symbol::Comma, f)?,
        });
        let close = self.expect(Symbol::RParen)?;
        let brackets = Brackets { open, close };
        Ok(ParenthesizedList { brackets, list })
    }

    fn function_call(
        &mut self,
        prefix_expr: PrefixExpr<'a>,
    ) -> Result<FunctionCall<'a>, ParserError<'a>> {
        let callee = lookahead!(self {
            Symbol::Colon => {
                let colon = self.expect(Symbol::Colon)?;
                let name = self.name()?;
                FunctionCallee::Method { object: Box::new(prefix_expr), colon, name }
            },
            @default => FunctionCallee::Expr(Box::new(prefix_expr)),
        });

        let args = lookahead!(self {
            Symbol::LBrace => FunctionArgs::TableConstructor(self.table_constructor()?),
            StringPredicate => FunctionArgs::StringLit(self.string()?),
            Symbol::LParen => FunctionArgs::ParenthesizedList(self.parenthesized_list(|s| s.expr().map(Box::new))?),
        });

        Ok(FunctionCall { callee, args })
    }

    fn table_constructor(&mut self) -> Result<TableConstructor<'a>, ParserError<'a>> {
        let open = self.expect(Symbol::LBrace)?;
        let mut fields = Vec::<TableField<'a>>::new();
        let close = loop {
            // There's alreay some fields in the table
            if let Some(last) = fields.last_mut() {
                // No more table fields
                if last.separator.is_none() {
                    // Comma: more fields, Semicolon: other parts, RBrace: end.
                    let t = self.expect(&[Symbol::Comma, Symbol::SemiColon, Symbol::RBrace][..])?;
                    if matches!(t.token.inner(), TokenInner::Symbol(Symbol::RBrace)) {
                        break t;
                    } else {
                        last.separator = Some(t);
                    }
                }
            }

            let (key, value) = lookahead!(self {
                Symbol::RBrace => break self.expect(Symbol::RBrace)?,
                IdentifierPredicate => {
                    let key = self.name()?;
                    lookahead!(self {
                        Symbol::Assign => {
                            let eq = self.expect(Symbol::Assign)?;
                            let value = self.expr()?;
                            (Some((TableKey::Name { key }, eq)), value)
                        },
                        @default => {
                            let prefix = self.prefix_expr_right(PrefixExpr::Var(Var::Name(key)))?;
                            let expr = self.expr_rec_right(Expr::Prefix(prefix), 0)?;
                            (None, expr)
                        },
                    })
                },
                Symbol::LBracket => {
                    let open = self.expect(Symbol::LBracket)?;
                    let key = Box::new(self.expr()?);
                    let close = self.expect(Symbol::RBracket)?;
                    let eq = self.expect(Symbol::Assign)?;
                    let value = self.expr()?;
                    let key = TableKey::Expr { brackets: Brackets { open, close }, key };
                    (Some((key, eq)), value)
                },
                @default => (None, self.expr()?),
            });

            fields.push(TableField {
                key,
                value: Box::new(value),
                separator: None,
            });
        };

        Ok(TableConstructor {
            brackets: Brackets { open, close },
            fields,
        })
    }

    fn block(&mut self) -> Result<Block<'a>, ParserError<'a>> {
        let mut statements = Vec::new();
        while let Some(t) = self.lexer.peek().and_then(|v| v.as_ref().ok()) {
            if matches!(t.token.inner(), TokenInner::Symbol(Symbol::Return)) {
                statements.push(Statement::Return(self.return_stat()?));
                break;
            }
            if Self::BLOCK_TERMINATORS.contains(t.token.inner()) {
                break;
            }
            statements.push(self.statement()?);
        }

        Ok(Block { statements })
    }

    fn empty_stat(&mut self) -> Result<EmptyStat<'a>, ParserError<'a>> {
        let semi = self.expect(Symbol::SemiColon)?;
        Ok(EmptyStat(semi))
    }

    fn block_stat(&mut self) -> Result<BlockStat<'a>, ParserError<'a>> {
        let do_ = self.expect(Symbol::Do)?;
        let block = Box::new(self.block()?);
        let end = self.expect(Symbol::End)?;
        Ok(BlockStat { do_, block, end })
    }

    fn while_stat(&mut self) -> Result<WhileStat<'a>, ParserError<'a>> {
        // Push old loop status
        let was_inside_loop = self.is_inside_loop;
        self.is_inside_loop = true;
        let while_ = self.expect(Symbol::While)?;
        let condition = Box::new(self.expr()?);
        let do_ = self.expect(Symbol::Do)?;
        let block = Box::new(self.block()?);
        let end = self.expect(Symbol::End)?;
        let stat = WhileStat {
            while_,
            condition,
            do_,
            block,
            end,
        };
        self.is_inside_loop = was_inside_loop;
        Ok(stat)
    }

    fn for_stat(&mut self) -> Result<ForStat<'a>, ParserError<'a>> {
        let was_inside_loop = self.is_inside_loop;
        self.is_inside_loop = true;

        let for_ = self.expect(Symbol::For)?;
        let names = self.punctuated(Symbol::Comma, Self::name)?;
        let stat = if names.pairs.len() > 1 {
            self.generic_for(for_, names).map(ForStat::Generic)?
        } else {
            lookahead!(self {
                Symbol::In => self.generic_for(for_, names).map(ForStat::Generic)?,
                Symbol::Assign => self.numerical_for(for_, names).map(ForStat::Numerical)?,
            })
        };
        self.is_inside_loop = was_inside_loop;
        Ok(stat)
    }

    fn generic_for(
        &mut self,
        for_: TokenReference<'a>,
        names: Punctuated<'a, Name<'a>>,
    ) -> Result<GenericFor<'a>, ParserError<'a>> {
        let in_ = self.expect(Symbol::In)?;
        let exprs = self.punctuated(Symbol::Comma, |s| s.expr().map(Box::new))?;
        let do_ = self.expect(Symbol::Do)?;
        let block = Box::new(self.block()?);
        let end = self.expect(Symbol::End)?;

        Ok(GenericFor {
            for_,
            names,
            in_,
            exprs,
            do_,
            block,
            end,
        })
    }

    fn numerical_for(
        &mut self,
        for_: TokenReference<'a>,
        mut names: Punctuated<'a, Name<'a>>,
    ) -> Result<NumericalFor<'a>, ParserError<'a>> {
        let name = names.pairs.remove(0).0;
        let assign = self.expect(Symbol::Assign)?;
        let from = Box::new(self.expr()?);
        let comma = self.expect(Symbol::Comma)?;
        let to = Box::new(self.expr()?);
        let step = lookahead!(self {
            Symbol::Comma => {
                let comma = self.expect(Symbol::Comma)?;
                let expr = Box::new(self.expr()?);
                Some((comma, expr))
            },
            @default => None,
        });
        let do_ = self.expect(Symbol::Do)?;
        let block = Box::new(self.block()?);
        let end = self.expect(Symbol::End)?;
        Ok(NumericalFor {
            for_,
            name,
            assign,
            from,
            comma,
            to,
            step,
            do_,
            block,
            end,
        })
    }

    fn return_stat(&mut self) -> Result<ReturnStat<'a>, ParserError<'a>> {
        let return_ = self.expect(Symbol::Return)?;
        let next = self.lexer.peek().and_then(|v| v.as_ref().ok());
        let has_expr = next
            .filter(|t| !Self::BLOCK_TERMINATORS.contains(&t.token.inner()))
            .is_some();
        let exprs = if has_expr {
            self.punctuated(Symbol::Comma, |s| s.expr().map(Box::new))?
        } else {
            Punctuated { pairs: Vec::new() }
        };

        let semi = lookahead!(self {
            Symbol::SemiColon => self.expect(Symbol::SemiColon).map(Some)?,
            @default => None,
        });
        Ok(ReturnStat {
            return_,
            exprs,
            semi,
        })
    }

    fn repeat_stat(&mut self) -> Result<RepeatStat<'a>, ParserError<'a>> {
        let was_inside_loop = self.is_inside_loop;
        self.is_inside_loop = true;

        let repeat = self.expect(Symbol::Repeat)?;
        let block = Box::new(self.block()?);
        let until = self.expect(Symbol::Until)?;
        let condition = self.expr()?;

        self.is_inside_loop = was_inside_loop;

        Ok(RepeatStat {
            repeat,
            block,
            until,
            condition,
        })
    }

    fn break_stat(&mut self) -> Result<BreakStat<'a>, ParserError<'a>> {
        let stat = self.expect(Symbol::Break).map(BreakStat)?;
        if self.is_inside_loop {
            Ok(stat)
        } else {
            Err(ParserError::BreakOutsideLoop { stat })
        }
    }

    fn label_stat(&mut self) -> Result<LabelStat<'a>, ParserError<'a>> {
        let preceding = self.expect(Symbol::DoubleColon)?;
        let name = self.name()?;
        let following = self.expect(Symbol::DoubleColon)?;

        Ok(LabelStat {
            preceding,
            name,
            following,
        })
    }

    fn goto_stat(&mut self) -> Result<GotoStat<'a>, ParserError<'a>> {
        let goto = self.expect(Symbol::Goto)?;
        let label = self.name()?;
        Ok(GotoStat { goto, label })
    }

    fn if_stat(&mut self) -> Result<IfStat<'a>, ParserError<'a>> {
        let if_ = self.expect(Symbol::If)?;
        let condition = self.expr()?;
        let then = self.expect(Symbol::Then)?;
        let block = Box::new(self.block()?);
        let mut elseifs = Vec::new();
        loop {
            lookahead!(self {
                Symbol::ElseIf => {
                    elseifs.push(self.else_if()?);
                },
                @default => break,
            })
        }

        let else_ = lookahead!(self {
            Symbol::Else => Some(self.else_()?),
            @default => None,
        });

        let end = self.expect(Symbol::End)?;

        Ok(IfStat {
            if_,
            condition,
            then,
            block,
            elseifs,
            else_,
            end,
        })
    }

    fn else_if(&mut self) -> Result<ElseIf<'a>, ParserError<'a>> {
        let elseif = self.expect(Symbol::ElseIf)?;
        let condition = self.expr()?;
        let then = self.expect(Symbol::Then)?;
        let block = self.block()?;

        Ok(ElseIf {
            elseif,
            condition,
            then,
            block,
        })
    }

    fn else_(&mut self) -> Result<Else<'a>, ParserError<'a>> {
        let else_ = self.expect(Symbol::Else)?;
        let block = self.block()?;
        Ok(Else { else_, block })
    }

    fn statement(&mut self) -> Result<Statement<'a>, ParserError<'a>> {
        lookahead!(self {
            Symbol::SemiColon => self.empty_stat().map(Statement::Empty),
            Symbol::Do => self.block_stat().map(Statement::Block),
            Symbol::While => self.while_stat().map(Statement::While),
            Symbol::For => self.for_stat().map(Statement::For),
            Symbol::Repeat => self.repeat_stat().map(Statement::Repeat),
            Symbol::Break => self.break_stat().map(Statement::Break),
            Symbol::Function => self.function_declaration(None).map(Statement::FunctionDeclaration),
            Symbol::DoubleColon => self.label_stat().map(Statement::Label),
            Symbol::Goto => self.goto_stat().map(Statement::Goto),
            Symbol::If => self.if_stat().map(Statement::If),
            Symbol::LParen => {
                let expr = self.prefix_expr()?;
                match expr {
                    PrefixExpr::Var(var) => self.assignment(var).map(Statement::Assignment),
                    PrefixExpr::Call(call) => Ok(Statement::FunctionCall(call)),
                    PrefixExpr::Parenthesized(expr) => Err(ParserError::StatementExpected { expr })
                }
            },
            IdentifierPredicate => {
                let expr = self.prefix_expr()?;
                match expr {
                    PrefixExpr::Var(var) => self.assignment(var).map(Statement::Assignment),
                    PrefixExpr::Call(call) => Ok(Statement::FunctionCall(call)),
                    PrefixExpr::Parenthesized(expr) => Err(ParserError::StatementExpected { expr })
                }
            },
            Symbol::Local => self.local(),
        })
    }

    fn var(&mut self) -> Result<Var<'a>, ParserError<'a>> {
        match self.prefix_expr()? {
            PrefixExpr::Var(v) => Ok(v),
            expr => Err(ParserError::VarExpected { expr }),
        }
    }

    fn varlist(&mut self, first: Var<'a>) -> Result<Punctuated<'a, Var<'a>>, ParserError<'a>> {
        let mut first = (first, None);
        let list = lookahead!(self {
            Symbol::Comma => {
                first.1 = self.expect(Symbol::Comma).map(Some)?;
                let mut rest = self.punctuated(Symbol::Comma, |s| s.var())?;
                rest.pairs.insert(0, first);
                rest
            },
            @default => Punctuated { pairs: vec![first] },
        });
        Ok(list)
    }

    fn assignment(&mut self, first: Var<'a>) -> Result<AssignmentStat<'a>, ParserError<'a>> {
        let vars = self.varlist(first)?;
        let assign = self.expect(Symbol::Assign)?;
        let exprs = self.punctuated(Symbol::Comma, |s| s.expr().map(Box::new))?;
        Ok(AssignmentStat {
            vars,
            assign,
            exprs,
        })
    }

    fn local(&mut self) -> Result<Statement<'a>, ParserError<'a>> {
        let local = self.expect(Symbol::Local)?;

        lookahead!(self {
            Symbol::Function => self.function_declaration(Some(local)).map(Statement::FunctionDeclaration),
            @default => self.local_declaration(local).map(Statement::LocalDeclaration),
        })
    }

    fn local_declaration(
        &mut self,
        local: TokenReference<'a>,
    ) -> Result<LocalDeclarationStat<'a>, ParserError<'a>> {
        let names = self.punctuated(Symbol::Comma, |s| s.name())?;
        let definition = lookahead!(self {
            Symbol::Assign => {
                let assign = self.expect(Symbol::Assign)?;
                let exprs = self.punctuated(Symbol::Comma, |s| s.expr().map(Box::new))?;
                Some(LocalDefinition { assign, exprs })
            },
            @default => None,
        });

        Ok(LocalDeclarationStat {
            local,
            names,
            definition,
        })
    }

    fn function_declaration(
        &mut self,
        local: Option<TokenReference<'a>>,
    ) -> Result<FunctionDeclarationStat<'a>, ParserError<'a>> {
        let function = self.expect(Symbol::Function)?;
        let body = match local {
            Some(local) => {
                let name = self.name()?;
                let body = self.function_body()?;

                FunctionDeclarationStat::Local {
                    local,
                    function,
                    name,
                    body,
                }
            }
            // Non-local function declaration
            None => {
                let name = self.function_name()?;
                let body = self.function_body()?;

                FunctionDeclarationStat::Nonlocal {
                    function,
                    name,
                    body,
                }
            }
        };

        Ok(body)
    }

    fn function_name(&mut self) -> Result<FunctionName<'a>, ParserError<'a>> {
        let mut name = self.punctuated(Symbol::Dot, |s| s.name())?;

        let x = lookahead!(self {
            Symbol::Colon => {
                let colon = self.expect(Symbol::Colon)?;
                let method = self.name()?;

                FunctionName::Method { receiver: name, colon, method }
            },
            @default => if name.pairs.len() == 1 {
                FunctionName::PlainName(name.pairs.remove(0).0)
            } else {
                FunctionName::Indexed(name)
            },
        });

        Ok(x)
    }

    fn function_body(&mut self) -> Result<FunctionBody<'a>, ParserError<'a>> {
        let was_inside_loop = self.is_inside_loop;
        self.is_inside_loop = false;

        let mut params = Vec::new();
        let open = self.expect(Symbol::LParen)?;

        let mut vararg = None;

        let close = lookahead!(self {
            // No argument
            Symbol::RParen => self.expect(Symbol::RParen)?,
            // Variadic
            Symbol::Dots => {
                vararg.replace(self.vararg()?);
                self.expect(Symbol::RParen)?
            },
            // named arguments
            @default => {
                params.push((self.name()?, None));

                loop {
                    lookahead!(self {
                        Symbol::Comma => {
                            params.last_mut().unwrap().1.replace(self.expect(Symbol::Comma)?);
                            lookahead!(self {
                                Symbol::Dots => {
                                    vararg.replace(self.vararg()?);
                                    break self.expect(Symbol::RParen)?;
                                },
                                @default => params.push((self.name()?, None)),
                            });
                        },
                        Symbol::RParen => break self.expect(Symbol::RParen)?,
                    });
                }
            },
        });

        let block = Box::new(self.block()?);
        let end = self.expect(Symbol::End)?;
        let params = ParenthesizedList {
            brackets: Brackets { open, close },
            list: Punctuated { pairs: params },
        };
        self.is_inside_loop = was_inside_loop;
        Ok(FunctionBody {
            params,
            vararg,
            block,
            end,
        })
    }

    fn vararg(&mut self) -> Result<VarArgs<'a>, ParserError<'a>> {
        self.expect(Symbol::Dots).map(VarArgs)
    }

    fn function_expr(&mut self) -> Result<FunctionExpr<'a>, ParserError<'a>> {
        let function = self.expect(Symbol::Function)?;
        let body = self.function_body()?;
        Ok(FunctionExpr { function, body })
    }
}
