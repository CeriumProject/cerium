use crate::ast::compilation::{Compilable, ConstCompilable, ConstContext};
use crate::ast::compilation::context::Context;
use crate::ast::expression::optimize::{OptimizeExpression, OptimizeRangedExpression};
use crate::ast::{CeriumType, Expression, Qualifier};
use crate::error::{CompilerResult, CouldNotResolveType, FalseFieldType, UnassignedField};
use crate::ranged::Ranged;
use chasm_ir::Operand;

#[derive(Debug, Clone, PartialEq)]
pub struct StructInitialization {
    pub name: Ranged<Qualifier>,
    pub fields: Vec<(Ranged<Qualifier>, Ranged<Expression>)>,
}

impl Compilable for StructInitialization {
    fn compile(
        &self,
        _ctx: &mut Context,
        _then: &mut dyn FnMut(&Operand, &CeriumType, &mut Context) -> CompilerResult<()>,
    ) -> CompilerResult<()> {
        todo!()
    }

    fn compile_mut(
        &self,
        _ctx: &mut Context,
        _then: &mut dyn FnMut(&Operand, &CeriumType, &mut Context) -> CompilerResult<()>,
    ) -> CompilerResult<()> {
        todo!()
    }

    fn compile_unit(&self, _ctx: &mut Context) -> CompilerResult<()> {
        todo!()
    }

    fn compile_into(&self, _ctx: &mut Context, _operand: &Operand) -> CompilerResult<CeriumType> {
        todo!()
    }
}

impl ConstCompilable for StructInitialization {
    fn compile_const(&self, ctx: &mut ConstContext) -> CompilerResult<(Vec<Operand>, CeriumType)> {
        let struct_fields = ctx
            .lookup_struct(&self.name.1)
            .ok_or_else(|| CouldNotResolveType { name: self.name.clone() })?;
        let mut words = Vec::new();
        for (field_name, field_type) in struct_fields {
            let ((range, _), value) = self.fields
                .iter()
                .find(|((_, name), _)| *name == *field_name)
                .ok_or_else(|| UnassignedField {
                    range: todo!("store full range of itself"),
                    field: field_name.clone(),
                })?;
            let (op, r#type) = value.1.compile_const(unsafe {
                #[allow(mutable_transmutes)]
                std::mem::transmute::<&_, &mut _>(ctx)
            })?;
            if *field_type != r#type {
                Err(FalseFieldType {
                    field: (range.clone(), field_name.clone()),
                    expected: field_type.clone(),
                    actual: r#type,
                })?
            }
            words.extend(op);
        }
        Ok((words, CeriumType::Struct(self.name.1.clone())))
    }
}

impl OptimizeExpression for StructInitialization {
    fn optimize(self) -> Expression {
        Expression::StructInitialization(Box::new(StructInitialization {
            name: self.name,
            fields: self
                .fields
                .into_iter()
                .map(|(name, value)| (name, value.optimize()))
                .collect(),
        }))
    }
}
