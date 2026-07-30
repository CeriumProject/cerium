mod definition;
mod expression;
mod macros;
mod multi_peek;

use crate::ast::{CeriumType, PtrPrefix, Qualifier, Script};
use crate::error::{CompilerError, CompilerResult, UnexpectedTokenError};
use crate::lexer::Lexer;
use crate::parser::multi_peek::{IntoMultiPeek, MultiPeek};
use crate::ranged::Ranged;
use crate::token::Token;
use crate::{expect_token, next_matches};
use std::ops::RangeInclusive;

fn join_ranges<Lhs, Rhs>(lhs: &Ranged<Lhs>, rhs: &Ranged<Rhs>) -> RangeInclusive<usize> {
    *lhs.0.start()..=*rhs.0.end()
}

pub struct Parser<'a> {
    // TODO: replace with custom MultiPeek<>
    lexer: MultiPeek<Lexer<'a>>,
}

impl<'a> Parser<'a> {
    pub fn new(lexer: Lexer<'a>) -> Self {
        Parser {
            lexer: lexer.multi_peek(),
        }
    }

    pub fn parse(&mut self) -> CompilerResult<Script> {
        let mut definitions = Vec::new();
        while let Some(definition) = self.parse_definition() {
            definitions.push(definition?.optimize());
        }
        Ok(Script { definitions })
    }

    fn parse_qualifier(&mut self) -> CompilerResult<Ranged<Qualifier>> {
        let (start, mut end, mut scopes) = expect_token!(
            self.lexer,
            (range, Token::Ident(ident)),
            (*range.start(), *range.end(), vec![ident])
        )?;
        while !matches!(self.lexer.peek_nth(1), Some(Ok((_, Token::LessThan))))
            && next_matches!(self.lexer, Token::Scope)
        {
            expect_token!(self.lexer, (range, Token::Ident(ident)), {
                end = *range.end();
                scopes.push(ident);
            })?;
        }
        Ok((start..=end, Qualifier::new(scopes)))
    }

    fn parse_type(&mut self) -> CompilerResult<Ranged<CeriumType>> {
        if matches!(self.lexer.peek(), Some(Ok((_, Token::Ident(_))))) {
            let (range, name) = self.parse_qualifier()?;
            return Ok((range, CeriumType::Struct(name)));
        }
        match expect_token!(self.lexer, token, token)? {
            (range, Token::I16) => Ok((range, CeriumType::I16)),
            (range, Token::U16) => Ok((range, CeriumType::U16)),
            (range, Token::F16) => Ok((range, CeriumType::F16)),
            (range, Token::Bool) => Ok((range, CeriumType::Bool)),
            (range, Token::Char) => Ok((range, CeriumType::Char)),
            (mut range, Token::Any) => {
                let size = if next_matches!(self.lexer, Token::LBracket) {
                    let size = expect_token!(self.lexer, (sub_range, Token::Number(ident)), {
                        range = *range.start()..=*sub_range.end();
                        ident
                    })?;
                    let Ok(size) = size.parse::<usize>() else {
                        todo!()
                    };
                    expect_token!(self.lexer, Token::RBracket)?;
                    size
                } else {
                    1
                };
                Ok((range, CeriumType::Any(size)))
            }
            (mut range, Token::Undefined) => {
                let size = if next_matches!(self.lexer, Token::LBracket) {
                    let size = expect_token!(self.lexer, (sub_range, Token::Number(ident)), {
                        range = *range.start()..=*sub_range.end();
                        ident
                    })?;
                    let Ok(size) = size.parse::<usize>() else {
                        todo!()
                    };
                    expect_token!(self.lexer, Token::RBracket)?;
                    size
                } else {
                    1
                };
                Ok((range, CeriumType::Undefined(size)))
            }
            (start_range, Token::Ampersand) => {
                let mut prefixes = PtrPrefix::default();
                if next_matches!(self.lexer, Token::Sized) {
                    prefixes.sized = true;
                }
                let (end_range, inner_type) = self.parse_type()?;
                Ok((
                    *start_range.start()..=*end_range.end(),
                    CeriumType::Reference(prefixes, Box::new(inner_type)),
                ))
            }
            // TODO: refactor ts
            (start_range, Token::Fn) => {
                let generics = match self.lexer.peek() {
                    Some(Ok((_, Token::LessThan))) => {
                        self.parse_generics(|parser| parser.parse_qualifier().map(|(_, q)| q))?
                            .1
                    }
                    _ => Vec::new(),
                };
                expect_token!(self.lexer, (_, Token::LParen), {})?;
                let mut param_types = Vec::new();
                while !matches!(self.lexer.peek(), Some(Ok((_, Token::RParen)))) {
                    let (_, param_type) = self.parse_type()?;
                    param_types.push(param_type);
                    if self
                        .lexer
                        .next_if(|t| matches!(t, Ok((_, Token::Comma))))
                        .is_none()
                    {
                        break;
                    }
                }
                let mut end =
                    expect_token!(self.lexer, (end_range, Token::RParen), *end_range.end())?;
                let return_type = if let Some(Ok(_)) =
                    self.lexer.next_if(|t| matches!(t, Ok((_, Token::Arrow))))
                {
                    let (range, return_type) = self.parse_type()?;
                    end = *range.end();
                    Some(Box::new(return_type))
                } else {
                    None
                };
                Ok((
                    *start_range.start()..=end,
                    if generics.is_empty() {
                        CeriumType::Function(param_types, return_type)
                    } else {
                        CeriumType::GenericFunction(generics, param_types, return_type)
                    },
                ))
            }
            (range, token) => Err(CompilerError::UnexpectedTokenError(UnexpectedTokenError {
                range,
                token,
            })),
        }
    }

    fn parse_generics<T>(
        &mut self,
        parser: fn(&mut Parser<'a>) -> CompilerResult<T>,
    ) -> CompilerResult<Ranged<Vec<T>>> {
        let mut generics = Vec::new();
        let start = *expect_token!(self.lexer, Token::LessThan)?.start();
        let mut end = start;
        while next_matches!(self.lexer, (range, Token::GreaterThan), end = *range.end()).is_none() {
            generics.push(parser(self)?);
            if next_matches!(self.lexer, (range, Token::GreaterThan), end = *range.end()).is_some()
            {
                break;
            }
            expect_token!(self.lexer, Token::Comma)?;
        }
        Ok((start..=end, generics))
    }
}
