use crate::ast::compilation::context::Context;
use crate::ast::compilation::{Compilable, ConstCompilable, ConstContext};
use crate::ast::expression::optimize::{OptimizeExpression, OptimizeRangedExpression};
use crate::ast::{CeriumType, Expression};
use crate::error::CompilerResult;
use crate::ranged::Ranged;
use chasm_ir::Operand;

#[derive(Debug, Clone, PartialEq)]
pub struct Array {
    pub elements: Vec<Ranged<Expression>>,
}

impl Compilable for Array {
    fn compile(
        &self,
        _ctx: &mut Context,
        _then: &mut dyn FnMut(&Operand, &CeriumType, &mut Context) -> CompilerResult<()>,
    ) -> CompilerResult<()> {
        todo!("can only be const")
    }

    fn compile_mut(
        &self,
        _ctx: &mut Context,
        _then: &mut dyn FnMut(&Operand, &CeriumType, &mut Context) -> CompilerResult<()>,
    ) -> CompilerResult<()> {
        todo!("can only be const")
    }

    fn compile_unit(&self, _ctx: &mut Context) -> CompilerResult<()> {
        todo!("can only be const")
    }

    fn compile_into(&self, _ctx: &mut Context, _operand: &Operand) -> CompilerResult<CeriumType> {
        todo!("can only be const")
    }
}

impl ConstCompilable for Array {
    fn compile_const(&self, ctx: &mut ConstContext) -> CompilerResult<(Vec<Operand>, CeriumType)> {
        let (ops, types) = self.elements
            .iter()
            .map(|(_, expression)| expression.compile_const(ctx))
            .try_fold((Vec::new(), Vec::new()), |mut result, op_type| {
                result.extend([op_type?]);
                CompilerResult::<(Vec<_>, Vec<_>)>::Ok(result)
            })?;
        let r#type = match types.as_slice() {
            [] => todo!("error"),
            [former_type, rest @ ..] => {
                let mismatches = rest
                    .iter()
                    .enumerate()
                    .filter(|(_, latter_type)| **latter_type != *former_type)
                    .collect::<Vec<_>>();
                if mismatches.is_empty() {
                    former_type.clone()
                } else {
                    dbg!(mismatches);
                    todo!("error")
                }
            }
        };
        let ops = ops.into_iter().flatten().collect();
        Ok((ops, r#type))
    }
}

impl OptimizeExpression for Array {
    fn optimize(self) -> Expression {
        let elements = self
            .elements
            .into_iter()
            .map(Ranged::<Expression>::optimize)
            .collect();
        Expression::Array(Box::new(Array { elements }))
    }
}
