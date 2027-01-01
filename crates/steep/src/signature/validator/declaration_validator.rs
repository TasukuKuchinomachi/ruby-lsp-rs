use std::{cell::RefCell, rc::Rc};

use rbs_definition::{
    ancestor_builder::check_type_application,
    ast::{
        Attribute, ClassDeclaration, Declaration, InterfaceDeclaration, Member, MemberKind,
        MethodDefinition, MethodKind, MethodType, MixinKind, ModuleDeclaration, ModuleSelf,
        Type as RbsType, TypeName, TypeNameKind, TypeParameter, VariableKind,
    },
    collections::{HashMap, HashSet},
    environment::{Environment, declaration_location},
    errors::RbsError,
    location::Location,
};
use steep_interface::builder::Builder;

use crate::{
    annotations_helper, ruby_exception,
    signature::{
        diagnostic::{Diagnostic, from_rbs_error},
        validator::{
            ModuleTypes, SignatureValidation, ValidationResults, Validator, ValidatorCache,
            interface_context, upper_bounds,
        },
    },
};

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

pub struct DeclarationValidation {
    source_indexes: HashMap<String, usize>,
    definition_results: ValidationResults,
}

impl DeclarationValidation {
    pub fn new(environment: &Environment) -> DeclarationValidation {
        DeclarationValidation {
            source_indexes: environment
                .sources
                .iter()
                .enumerate()
                .filter_map(|(index, source)| {
                    let location = source.declarations.iter().find_map(declaration_location)?;
                    Some((location.name().to_string(), index))
                })
                .collect(),
            definition_results: ValidationResults::default(),
        }
    }
}

impl SignatureValidation for DeclarationValidation {
    fn validate_path(
        &self,
        builder: &Builder,
        cache: Rc<ValidatorCache>,
        path: &str,
    ) -> Vec<Diagnostic> {
        let declaration_validator = DeclarationValidator {
            validator: Validator::with_cache(builder, cache),
            validation: self,
            validated_definitions: RefCell::default(),
        };
        if let Some(index) = self.source_indexes.get(path) {
            let environment = builder.definition_builder.environment();
            for declaration in &environment.sources[*index].declarations {
                declaration_validator.validate_declaration(declaration, None);
            }
        }
        declaration_validator
            .validator
            .into_errors()
            .iter()
            .flat_map(|diagnostic| diagnostic.relocated_to_each_location_in(path))
            .collect()
    }
}

struct DeclarationValidator<'builder, 'validation> {
    validator: Validator<'builder>,
    validation: &'validation DeclarationValidation,
    validated_definitions: RefCell<HashSet<TypeName>>,
}

impl DeclarationValidator<'_, '_> {
    fn validate_declaration(&self, declaration: &Declaration, outer: Option<&TypeName>) {
        match declaration {
            Declaration::Class(class) => {
                self.validate_class_or_module(&ClassOrModule::from(&**class), || {
                    if let Some(super_class) = &class.super_class {
                        self.validator.rescue_validation_errors(|| {
                            self.validate_ancestor(
                                &super_class.name,
                                &super_class.args,
                                super_class.location.as_ref(),
                            )
                        });
                    }
                });
            }
            Declaration::Module(module) => {
                self.validate_class_or_module(&ClassOrModule::from(&**module), || {
                    for self_type in &module.self_types {
                        self.validator
                            .rescue_validation_errors(|| self.validate_module_self(self_type));
                    }
                });
            }
            Declaration::Interface(interface) => {
                self.validate_interface_declaration(interface);
                self.validate_definition_once(&interface.name);
            }
            Declaration::TypeAlias(alias) => self.validator.validate_alias_in(
                &self.validator.environment().type_alias_declarations[&alias.name],
                outer,
            ),
            Declaration::Constant(constant) => {
                self.validator.validate_constant(&constant.name, constant)
            }
            Declaration::Global(global) => self.validator.validate_global(global),
            Declaration::ClassAlias(alias) => {
                self.validator.rescue_validation_errors(|| {
                    self.validator.validate_one_class_alias(
                        &self.validator.environment().class_alias_declarations[&alias.new_name],
                    )
                });
            }
        }
    }

    fn validate_class_or_module(
        &self,
        declaration: &ClassOrModule,
        validate_ancestors: impl FnOnce(),
    ) {
        self.validator.rescue_validation_errors(|| {
            self.validator
                .definition_builder()
                .ensure_namespace(&declaration.name.namespace, declaration.location)?;
            let is_deprecation_itself =
                annotations_helper::deprecated_annotation(declaration.annotations).is_some();
            if !(declaration.declared_in_ruby || is_deprecation_itself) {
                self.validator.validate_type_name_deprecation(
                    declaration.name,
                    declaration.name_location.cloned(),
                );
            }
            self.validator
                .validate_type_params(declaration.type_parameters)
        });

        let types = ModuleTypes::new(declaration.name, declaration.type_parameters);
        self.validator.with_context(types.instance_context(), || {
            self.validator.with_bounds(
                upper_bounds(self.validator.builder, declaration.type_parameters),
                || {
                    validate_ancestors();
                    for member in declaration.members {
                        self.validator
                            .rescue_validation_errors(|| self.validate_member(member, &types));
                    }
                },
            )
        });

        self.validate_definition_once(declaration.name);
        for member in declaration.members {
            if let Member::Declaration(nested) = member {
                self.validate_declaration(nested, Some(declaration.name));
            }
        }
    }

    fn validate_member(&self, member: &Member, types: &ModuleTypes) -> Result<(), RbsError> {
        let in_singleton = |validate: &dyn Fn() -> Result<(), RbsError>| {
            self.validator
                .with_context(types.singleton_context(), validate)
        };
        match member {
            Member::MethodDefinition(definition) => {
                self.validate_method_definition(definition, types)
            }
            Member::Attribute(Attribute { type_, kind, .. }) => match kind {
                MemberKind::Instance => self.validator.validate_type(type_),
                MemberKind::Singleton => in_singleton(&|| self.validator.validate_type(type_)),
            },
            Member::Variable(variable) => match variable.variable_kind {
                VariableKind::InstanceVariable | VariableKind::ClassVariable => {
                    self.validator.validate_type(&variable.type_)
                }
                VariableKind::ClassInstanceVariable => {
                    in_singleton(&|| self.validator.validate_type(&variable.type_))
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
                self.validator.with_context(types.singleton_context(), || {
                    self.validate_method_type(&overload.method_type)
                })?;
            }
        }
        Ok(())
    }

    fn validate_method_type(&self, method_type: &MethodType) -> Result<(), RbsError> {
        self.validator.with_bounds(
            upper_bounds(self.validator.builder, &method_type.type_parameters),
            || {
                method_type
                    .each_type()
                    .into_iter()
                    .try_for_each(|type_| self.validator.validate_type(type_))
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
                    self.validator
                        .validate_type_name_deprecation(name, location.clone());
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
            self.validator
                .validate_type_name_deprecation(name, location.cloned());
        }
        let definition = match name.kind() {
            TypeNameKind::Class => {
                let Some(normalized) = self.validator.environment().normalize_type_name(name)
                else {
                    return Ok(());
                };
                self.validator
                    .definition_builder()
                    .build_instance(&normalized)?
            }
            TypeNameKind::Interface => {
                if !self
                    .validator
                    .environment()
                    .interface_declarations
                    .contains_key(name)
                {
                    return Ok(());
                }
                self.validator.definition_builder().build_interface(name)?
            }
            TypeNameKind::Alias => return Ok(()),
        };
        let parameters = &definition.type_parameters;
        check_type_application(name, args, parameters, location)?;
        if args.is_empty() {
            return Ok(());
        }
        self.validator.validate_type_application_constraints(
            name,
            parameters,
            args,
            location.cloned(),
        )?;
        args.iter()
            .try_for_each(|arg| self.validator.validate_type(arg))
    }

    fn validate_interface_declaration(&self, interface: &InterfaceDeclaration) {
        self.validator.rescue_validation_errors(|| {
            self.validator
                .definition_builder()
                .ensure_namespace(&interface.name.namespace, interface.location.as_ref())?;
            self.validator
                .validate_type_params(&interface.type_parameters)
        });
        let context = interface_context(&interface.name, &interface.type_parameters);
        self.validator.with_context(context, || {
            self.validator.with_bounds(
                upper_bounds(self.validator.builder, &interface.type_parameters),
                || {
                    for member in &interface.members {
                        self.validator
                            .rescue_validation_errors(|| self.validate_interface_member(member));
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

    fn validate_definition_once(&self, name: &TypeName) {
        let is_first = self.validated_definitions.borrow_mut().insert(name.clone());
        if !is_first {
            return;
        }
        let diagnostics = self
            .validation
            .definition_results
            .get_or_validate(name, || {
                let definition_validator = DeclarationValidator {
                    validator: Validator::with_cache(
                        self.validator.builder,
                        self.validator.cache.clone(),
                    ),
                    validation: self.validation,
                    validated_definitions: RefCell::default(),
                };
                definition_validator.validate_definition(name);
                definition_validator.validator.into_errors()
            });
        for diagnostic in diagnostics {
            self.validator.push(diagnostic);
        }
    }

    fn validate_definition(&self, name: &TypeName) {
        let result = if name.kind() == TypeNameKind::Interface {
            self.validator
                .definition_builder()
                .build_interface(name)
                .map(|_| ())
        } else {
            self.validate_class_definition(name)
        };
        match result {
            // The declarations report them, at their locations in the validated source.
            Ok(())
            | Err(RbsError::NoTypeFound { .. } | RbsError::InvalidTypeApplication { .. }) => {}
            Err(error) => match from_rbs_error(&error, Some(&self.validator.builder.factory)) {
                Ok(diagnostic) => self.validator.push(diagnostic),
                Err(_) => ruby_exception::raise(error),
            },
        }
    }

    fn validate_class_definition(&self, name: &TypeName) -> Result<(), RbsError> {
        let definition = self.validator.definition_builder().build_instance(name)?;
        let types = ModuleTypes::new(name, &definition.type_parameters);
        self.validator.with_context(types.instance_context(), || {
            self.validator.with_bounds(
                upper_bounds(self.validator.builder, &definition.type_parameters),
                || {
                    self.validator
                        .validate_instance_definition(name, &definition)
                },
            )
        })?;

        let definition = self.validator.definition_builder().build_singleton(name)?;
        self.validator.with_context(types.singleton_context(), || {
            self.validator
                .validate_singleton_definition(name, &definition)
        })
    }
}
