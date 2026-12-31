use rbs_definition::{
    ancestor_builder::check_type_application,
    ast::{
        Attribute, ClassDeclaration, ConstantDeclaration, Declaration, GlobalDeclaration,
        InterfaceDeclaration, Member, MemberKind, MethodDefinition, MethodKind, MethodType,
        MixinKind, ModuleDeclaration, ModuleSelf, Type as RbsType, TypeAliasDeclaration, TypeName,
        TypeNameKind, TypeParameter, VariableKind,
    },
    errors::RbsError,
    location::Location,
};
use steep_interface::types::Type;

use crate::{
    annotations_helper, ruby_exception,
    signature::{
        diagnostic::from_rbs_error,
        validator::{SignatureValidation, ValidationContext, Validator, upper_bounds},
    },
};

struct ModuleTypes {
    self_type: Type,
    class_type: Type,
    instance_type: Type,
}

impl ModuleTypes {
    fn new(name: &TypeName, type_parameters: &[TypeParameter]) -> ModuleTypes {
        ModuleTypes {
            self_type: Type::NameInstance {
                name: name.clone(),
                args: type_parameters
                    .iter()
                    .map(|parameter| Type::Var(parameter.name.clone()))
                    .collect(),
            },
            class_type: Type::Singleton(name.clone()),
            instance_type: Type::NameInstance {
                name: name.clone(),
                args: type_parameters.iter().map(|_| Type::Any).collect(),
            },
        }
    }

    fn instance_context(&self) -> ValidationContext {
        self.context(self.self_type.clone())
    }

    fn singleton_context(&self) -> ValidationContext {
        self.context(self.class_type.clone())
    }

    fn context(&self, self_type: Type) -> ValidationContext {
        ValidationContext {
            self_type: Some(self_type),
            class_type: Some(self.class_type.clone()),
            instance_type: Some(self.instance_type.clone()),
        }
    }
}

struct ClassOrModule<'declaration> {
    name: &'declaration TypeName,
    type_parameters: &'declaration [TypeParameter],
    members: &'declaration [Member],
    annotations: &'declaration [String],
    location: Option<&'declaration Location>,
    name_location: Option<&'declaration Location>,
    declared_in_ruby: bool,
}

impl<'declaration> From<&'declaration ClassDeclaration> for ClassOrModule<'declaration> {
    fn from(class: &'declaration ClassDeclaration) -> ClassOrModule<'declaration> {
        ClassOrModule {
            name: &class.name,
            type_parameters: &class.type_parameters,
            members: &class.members,
            annotations: &class.annotations,
            location: class.location.as_ref(),
            name_location: class.name_location.as_ref(),
            declared_in_ruby: class.declared_in_ruby,
        }
    }
}

impl<'declaration> From<&'declaration ModuleDeclaration> for ClassOrModule<'declaration> {
    fn from(module: &'declaration ModuleDeclaration) -> ClassOrModule<'declaration> {
        ClassOrModule {
            name: &module.name,
            type_parameters: &module.type_parameters,
            members: &module.members,
            annotations: &module.annotations,
            location: module.location.as_ref(),
            name_location: module.name_location.as_ref(),
            declared_in_ruby: module.declared_in_ruby,
        }
    }
}

impl Validator<'_> {
    pub(super) fn validate_declaration(
        &self,
        declaration: &Declaration,
        outer: Option<&TypeName>,
        validation: &SignatureValidation,
    ) {
        match declaration {
            Declaration::Class(class) => {
                self.validate_class_or_module(&ClassOrModule::from(&**class), validation, || {
                    if let Some(super_class) = &class.super_class {
                        self.rescue_validation_errors(|validator| {
                            validator.validate_ancestor(
                                &super_class.name,
                                &super_class.args,
                                super_class.location.as_ref(),
                            )
                        });
                    }
                });
            }
            Declaration::Module(module) => {
                self.validate_class_or_module(&ClassOrModule::from(&**module), validation, || {
                    for self_type in &module.self_types {
                        self.rescue_validation_errors(|validator| {
                            validator.validate_module_self(self_type)
                        });
                    }
                });
            }
            Declaration::Interface(interface) => {
                self.validate_interface_declaration(interface);
                validation.validate_definition_once(self, &interface.name);
            }
            Declaration::TypeAlias(alias) => self.validate_type_alias_declaration(alias, outer),
            Declaration::Constant(constant) => self.validate_constant_declaration(constant),
            Declaration::Global(global) => self.validate_global_declaration(global),
            Declaration::ClassAlias(alias) => {
                self.rescue_validation_errors(|validator| {
                    validator.validate_one_class_alias(
                        &validator.environment().class_alias_declarations[&alias.new_name],
                    )
                });
            }
        }
    }

    fn validate_class_or_module(
        &self,
        declaration: &ClassOrModule,
        validation: &SignatureValidation,
        validate_ancestors: impl FnOnce(),
    ) {
        self.rescue_validation_errors(|validator| {
            validator
                .definition_builder()
                .ensure_namespace(&declaration.name.namespace, declaration.location)?;
            let is_deprecation_itself =
                annotations_helper::deprecated_annotation(declaration.annotations).is_some();
            if !(declaration.declared_in_ruby || is_deprecation_itself) {
                validator.validate_type_name_deprecation(
                    declaration.name,
                    declaration.name_location.cloned(),
                );
            }
            validator.validate_type_params(declaration.type_parameters)
        });

        let types = ModuleTypes::new(declaration.name, declaration.type_parameters);
        self.with_context(types.instance_context(), || {
            self.with_bounds(
                upper_bounds(self.builder, declaration.type_parameters),
                || {
                    validate_ancestors();
                    for member in declaration.members {
                        self.rescue_validation_errors(|validator| {
                            validator.validate_member(member, &types)
                        });
                    }
                },
            )
        });

        validation.validate_definition_once(self, declaration.name);
        for member in declaration.members {
            if let Member::Declaration(nested) = member {
                self.validate_declaration(nested, Some(declaration.name), validation);
            }
        }
    }

    fn validate_member(&self, member: &Member, types: &ModuleTypes) -> Result<(), RbsError> {
        let in_singleton = |validate: &dyn Fn() -> Result<(), RbsError>| {
            self.with_context(types.singleton_context(), validate)
        };
        match member {
            Member::MethodDefinition(definition) => {
                self.validate_method_definition(definition, types)
            }
            Member::Attribute(Attribute { type_, kind, .. }) => match kind {
                MemberKind::Instance => self.validate_type(type_),
                MemberKind::Singleton => in_singleton(&|| self.validate_type(type_)),
            },
            Member::Variable(variable) => match variable.variable_kind {
                VariableKind::InstanceVariable | VariableKind::ClassVariable => {
                    self.validate_type(&variable.type_)
                }
                VariableKind::ClassInstanceVariable => {
                    in_singleton(&|| self.validate_type(&variable.type_))
                }
            },
            Member::Mixin(mixin) => {
                let validate =
                    || self.validate_ancestor(&mixin.name, &mixin.args, mixin.location.as_ref());
                match mixin.mixin_kind {
                    MixinKind::Include | MixinKind::Prepend => validate(),
                    MixinKind::Extend => in_singleton(&validate),
                }
            }
            Member::Alias(_) | Member::Visibility(_) | Member::Declaration(_) => Ok(()),
        }
    }

    fn validate_method_definition(
        &self,
        definition: &MethodDefinition,
        types: &ModuleTypes,
    ) -> Result<(), RbsError> {
        for overload in &definition.overloads {
            if definition.kind != MethodKind::Singleton {
                self.validate_method_type(&overload.method_type)?;
            }
            if definition.kind != MethodKind::Instance {
                self.with_context(types.singleton_context(), || {
                    self.validate_method_type(&overload.method_type)
                })?;
            }
        }
        Ok(())
    }

    fn validate_method_type(&self, method_type: &MethodType) -> Result<(), RbsError> {
        self.with_bounds(
            upper_bounds(self.builder, &method_type.type_parameters),
            || {
                method_type
                    .each_type()
                    .into_iter()
                    .try_for_each(|type_| self.validate_type(type_))
            },
        )
    }

    fn validate_module_self(&self, self_type: &ModuleSelf) -> Result<(), RbsError> {
        match self_type {
            ModuleSelf::Instance {
                name,
                args,
                location,
                ..
            } => self.validate_ancestor(name, args, location.as_ref()),
            ModuleSelf::Singleton { name, location, .. } => {
                if location.is_some() {
                    self.validate_type_name_deprecation(name, location.clone());
                }
                Ok(())
            }
        }
    }

    fn validate_ancestor(
        &self,
        name: &TypeName,
        args: &[RbsType],
        location: Option<&Location>,
    ) -> Result<(), RbsError> {
        if location.is_some() {
            self.validate_type_name_deprecation(name, location.cloned());
        }
        let definition = match name.kind() {
            TypeNameKind::Class => {
                let Some(normalized) = self.environment().normalize_type_name(name) else {
                    return Ok(());
                };
                self.definition_builder().build_instance(&normalized)?
            }
            TypeNameKind::Interface => {
                if !self.environment().interface_declarations.contains_key(name) {
                    return Ok(());
                }
                self.definition_builder().build_interface(name)?
            }
            TypeNameKind::Alias => return Ok(()),
        };
        let parameters = &definition.type_parameters;
        check_type_application(name, args, parameters, location)?;
        if args.is_empty() {
            return Ok(());
        }
        self.validate_type_application_constraints(name, parameters, args, location.cloned())?;
        args.iter().try_for_each(|arg| self.validate_type(arg))
    }

    fn validate_interface_declaration(&self, interface: &InterfaceDeclaration) {
        self.rescue_validation_errors(|validator| {
            validator
                .definition_builder()
                .ensure_namespace(&interface.name.namespace, interface.location.as_ref())?;
            validator.validate_type_params(&interface.type_parameters)
        });
        let context = ValidationContext {
            self_type: Some(Type::Interface {
                name: interface.name.clone(),
                args: interface
                    .type_parameters
                    .iter()
                    .map(|parameter| Type::Var(parameter.name.clone()))
                    .collect(),
            }),
            class_type: None,
            instance_type: None,
        };
        self.with_context(context, || {
            self.with_bounds(
                upper_bounds(self.builder, &interface.type_parameters),
                || {
                    for member in &interface.members {
                        self.rescue_validation_errors(|validator| {
                            validator.validate_interface_member(member)
                        });
                    }
                },
            )
        });
    }

    fn validate_interface_member(&self, member: &Member) -> Result<(), RbsError> {
        match member {
            Member::MethodDefinition(definition) => definition
                .overloads
                .iter()
                .try_for_each(|overload| self.validate_method_type(&overload.method_type)),
            Member::Mixin(mixin) if mixin.mixin_kind == MixinKind::Include => {
                self.validate_ancestor(&mixin.name, &mixin.args, mixin.location.as_ref())
            }
            _ => Ok(()),
        }
    }

    fn validate_type_alias_declaration(
        &self,
        alias: &TypeAliasDeclaration,
        outer: Option<&TypeName>,
    ) {
        let context = outer
            .and_then(|outer| self.environment().module_class_entry(outer))
            .map(|entry| ValidationContext {
                self_type: None,
                ..ModuleTypes::new(&entry.name, entry.type_parameters()).instance_context()
            })
            .unwrap_or_default();
        self.with_context(context, || {
            self.rescue_validation_errors(|validator| {
                validator.validate_one_alias_declaration(
                    &validator.environment().type_alias_declarations[&alias.name],
                )
            })
        });
    }

    fn validate_constant_declaration(&self, constant: &ConstantDeclaration) {
        self.rescue_validation_errors(|validator| {
            validator
                .definition_builder()
                .ensure_namespace(&constant.name.namespace, constant.location.as_ref())?;
            validator.validate_type(&constant.type_)
        });
    }

    fn validate_global_declaration(&self, global: &GlobalDeclaration) {
        self.rescue_validation_errors(|validator| validator.validate_type(&global.type_));
    }

    pub(super) fn validate_definition(&self, name: &TypeName) {
        let result = if name.kind() == TypeNameKind::Interface {
            self.definition_builder().build_interface(name).map(|_| ())
        } else {
            self.validate_class_definition(name)
        };
        match result {
            // The declarations report them, at their locations in the validated source.
            Ok(())
            | Err(RbsError::NoTypeFound { .. } | RbsError::InvalidTypeApplication { .. }) => {}
            Err(error) => match from_rbs_error(&error, Some(&self.builder.factory)) {
                Ok(diagnostic) => self.push(diagnostic),
                Err(_) => ruby_exception::raise(error),
            },
        }
    }

    fn validate_class_definition(&self, name: &TypeName) -> Result<(), RbsError> {
        let definition = self.definition_builder().build_instance(name)?;
        let types = ModuleTypes::new(name, &definition.type_parameters);
        self.with_context(types.instance_context(), || {
            self.with_bounds(
                upper_bounds(self.builder, &definition.type_parameters),
                || self.validate_instance_definition(name, &definition),
            )
        })?;

        let definition = self.definition_builder().build_singleton(name)?;
        self.with_context(types.singleton_context(), || {
            self.validate_singleton_definition(name, &definition)
        })
    }
}
