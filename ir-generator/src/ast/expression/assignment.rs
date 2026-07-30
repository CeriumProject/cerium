use crate::ast::compilation::Compilable;
use crate::ast::compilation::context::Context;
use crate::ast::dereference::Dereference;
use crate::ast::expression::Expression;
use crate::ast::expression::optimize::{OptimizeExpression, OptimizeRangedExpression};
use crate::ast::field_access::FieldAccess;
use crate::ast::{ArrayIndexation, CeriumType};
use crate::error::{
    CannotReadFieldsOnType, CompilerResult, CouldNotResolveField, IndexMustBeInteger,
    MismatchedAssignmentType, ValueNotDereferenceable,
};
use crate::ranged::Ranged;
use crate::unprocessable_unit;
use chasm_ir::{Operand, inst};

#[derive(Debug, Clone, PartialEq)]
pub struct Assignment {
    pub dest: Ranged<Expression>,
    pub source: Ranged<Expression>,
}

/*
Cannot use compile_into for assignment because the variable might be read after updated.
```
let x = 10;
x = x + 4 + x;
```
Checking recursively for operands does not help, because pointers might be used.
```
let x = 10;
let y = &x;
x = *y + 4 + *y;
```
Solution: leave problem to ir->asm step or also check recursively for (mutable) pointers.
TODO: recurse for matching operands/variables and (mutable) references
 */
impl Compilable for Assignment {
    fn compile(
        &self,
        _ctx: &mut Context,
        _then: &mut dyn FnMut(&Operand, &CeriumType, &mut Context) -> CompilerResult<()>,
    ) -> CompilerResult<()> {
        unprocessable_unit!()
    }

    fn compile_mut(
        &self,
        _ctx: &mut Context,
        _then: &mut dyn FnMut(&Operand, &CeriumType, &mut Context) -> CompilerResult<()>,
    ) -> CompilerResult<()> {
        unprocessable_unit!()
    }

    fn compile_unit(&self, ctx: &mut Context) -> CompilerResult<()> {
        self.source
            .1
            .compile(ctx, &mut |val_op, val_type, ctx| match &self.dest.1 {
                Expression::Variable(variable) => {
                    variable.compile(ctx, &mut |var_op, var_type, ctx| {
                        if !val_type.is_subtype_of(var_type, ctx.structs())? {
                            Err(MismatchedAssignmentType {
                                destination: (self.dest.0.clone(), var_type.clone()),
                                source: (self.source.0.clone(), val_type.clone()),
                            })?;
                        }
                        ctx.push_inst(inst!(Mov, op var_op.clone(), op val_op.clone()));
                        Ok(())
                    })
                }
                Expression::Dereference(reference) => {
                    let Dereference {
                        inner: (ref_range, reference),
                    } = reference.as_ref();
                    reference.compile(ctx, &mut |var_op, var_type, ctx| {
                        let CeriumType::Reference(_, var_type) = var_type else {
                            Err(ValueNotDereferenceable {
                                range: ref_range.clone(),
                                r#type: var_type.clone(),
                            })?
                        };
                        if !val_type.is_subtype_of(var_type, ctx.structs())? {
                            Err(MismatchedAssignmentType {
                                destination: (self.dest.0.clone(), var_type.as_ref().clone()),
                                source: (self.source.0.clone(), val_type.clone()),
                            })?;
                        }
                        ctx.push_inst(inst!(Write, op var_op.clone(), op val_op.clone()));
                        Ok(())
                    })
                }
                Expression::ArrayIndexation(box ArrayIndexation { array, index }) => {
                    array.1.compile_mut(ctx, &mut |arr_op, arr_type, ctx| {
                        index.1.compile(ctx, &mut |idx_op, idx_type, ctx| {
                            let (CeriumType::I16 | CeriumType::U16) = idx_type else {
                                Err(IndexMustBeInteger {
                                    range: index.0.clone(),
                                    encountered: idx_type.clone(),
                                })?
                            };
                            ctx.push_inst(inst!(Add, op arr_op.clone(), op idx_op.clone()));
                            self.source.1.compile(ctx, &mut |val_op, val_type, ctx| {
                                let CeriumType::Reference(_, var_type) = arr_type else {
                                    Err(ValueNotDereferenceable {
                                        range: array.0.clone(),
                                        r#type: arr_type.clone(),
                                    })?
                                };
                                if !val_type.is_subtype_of(var_type.as_ref(), ctx.structs())? {
                                    Err(MismatchedAssignmentType {
                                        destination: (
                                            self.dest.0.clone(),
                                            var_type.as_ref().clone(),
                                        ),
                                        source: (self.source.0.clone(), val_type.clone()),
                                    })?;
                                }
                                ctx.push_inst(inst!(Write, op arr_op.clone(), op val_op.clone()));
                                Ok(())
                            })?;
                            ctx.push_inst(inst!(Sub, op arr_op.clone(), op idx_op.clone()));
                            Ok(())
                        })
                    })
                }
                Expression::FieldAccess(box FieldAccess { structure, field }) => structure
                    .1
                    .compile_mut(ctx, &mut |struct_op, struct_type, ctx| {
                        let CeriumType::Reference(_, box CeriumType::Struct(struct_type)) =
                            struct_type
                        else {
                            Err(CannotReadFieldsOnType {
                                range: structure.0.clone(),
                                r#type: struct_type.clone(),
                            })?
                        };
                        let (offset, field_type) = ctx
                            .field_offset_and_type(struct_type, &field.1)
                            .ok_or_else(|| CouldNotResolveField {
                                maybe_struct_type: CeriumType::Struct(struct_type.clone()),
                                name: field.clone(),
                            })?;
                        ctx.push_inst(inst!(Add, op struct_op.clone(), val offset as u16));
                        self.source.1.compile(ctx, &mut |val_op, val_type, ctx| {
                            if !val_type.is_subtype_of(&field_type, ctx.structs())? {
                                Err(MismatchedAssignmentType {
                                    destination: (self.dest.0.clone(), field_type.clone()),
                                    source: (self.source.0.clone(), val_type.clone()),
                                })?;
                            }
                            ctx.push_inst(inst!(Write, op struct_op.clone(), op val_op.clone()));
                            Ok(())
                        })?;
                        ctx.push_inst(inst!(Sub, op struct_op.clone(), val offset as u16));
                        Ok(())
                    }),
                _ => todo!("error"),
            })
    }

    fn compile_into(&self, _ctx: &mut Context, _operand: &Operand) -> CompilerResult<CeriumType> {
        unprocessable_unit!()
    }
}

impl OptimizeExpression for Assignment {
    fn optimize(self) -> Expression {
        Expression::Assignment(Box::new(Assignment {
            dest: self.dest.optimize(),
            source: self.source.optimize(),
        }))
    }
}
