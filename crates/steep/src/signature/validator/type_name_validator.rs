use std::rc::Rc;

use rbs_definition::{
    ancestor_builder::{Ancestor, AncestorSource},
    ast::{Declaration, Member, TypeName, TypeNameKind},
    collections::{HashMap, IndexSet},
    definition_builder::Definition,
    environment::{ClassOrModuleDeclaration, Environment, declaration_location},
    errors::RbsError,
};
use steep_interface::builder::Builder;

use crate::{
    annotations_helper,
    signature::{
        diagnostic::Diagnostic,
        validator::{
            ModuleTypes, SignatureValidation, ValidationResults, Validator, ValidatorCache,
            interface_context, upper_bounds,
        },
    },
};

pub struct TypeNameValidation {
    type_names: HashMap<String, IndexSet<TypeName>>,
    constant_names: HashMap<String, Vec<TypeName>>,
    global_names: HashMap<String, Vec<String>>,
    results: ValidationResults,
}

impl TypeNameValidation {
    pub fn new(environment: &Environment) -> TypeNameValidation {
        let mut type_names: HashMap<String, IndexSet<TypeName>> = HashMap::default();
        for source in &environment.sources {
            for declaration in &source.declarations {
                if let Some(location) = declaration_location(declaration) {
                    collect_type_names(
                        declaration,
                        type_names.entry(location.name().to_string()).or_default(),
                    );
                }
            }
        }
        let mut constant_names: HashMap<String, Vec<TypeName>> = HashMap::default();
        for (name, entry) in &environment.constant_declarations {
            if let Some(location) = &entry.declaration.location {
                constant_names
                    .entry(location.name().to_string())
                    .or_default()
                    .push(name.clone());
            }
        }
        let mut global_names: HashMap<String, Vec<String>> = HashMap::default();
        for (name, declaration) in &environment.global_declarations {
            if let Some(location) = &declaration.location {
                global_names
                    .entry(location.name().to_string())
                    .or_default()
                    .push(name.clone());
            }
        }
        TypeNameValidation {
            type_names,
            constant_names,
            global_names,
            results: ValidationResults::default(),
        }
    }
}

impl SignatureValidation for TypeNameValidation {
    fn validate_path(
        &self,
        builder: &Builder,
        cache: Rc<ValidatorCache>,
        path: &str,
    ) -> Vec<Diagnostic> {
        let validator = Validator::with_cache(builder, cache.clone());
        let environment = validator.environment();
        for type_name in self.type_names.get(path).into_iter().flatten() {
            let diagnostics = self.results.get_or_validate(type_name, || {
                let type_name_validator = TypeNameValidator {
                    validator: Validator::with_cache(builder, cache.clone()),
                };
                type_name_validator.validate(type_name);
                type_name_validator.validator.into_errors()
            });
            for diagnostic in diagnostics {
                validator.push(diagnostic);
            }
        }
        for name in self.constant_names.get(path).into_iter().flatten() {
            validator.validate_constant(name, &environment.constant_declarations[name].declaration);
        }
        for name in self.global_names.get(path).into_iter().flatten() {
            validator.validate_global(&environment.global_declarations[name]);
        }
        validator
            .into_errors()
            .into_iter()
            .filter(|diagnostic| diagnostic.path() == Some(path))
            .collect()
    }
}

fn collect_type_names(declaration: &Declaration, names: &mut IndexSet<TypeName>) {
    let name = match declaration {
        Declaration::Class(class) => {
            for member in &class.members {
                if let Member::Declaration(inner) = member {
                    collect_type_names(inner, names);
                }
            }
            &class.name
        }
        Declaration::Module(module) => {
            for member in &module.members {
                if let Member::Declaration(inner) = member {
                    collect_type_names(inner, names);
                }
            }
            &module.name
        }
        Declaration::Interface(interface) => &interface.name,
        Declaration::TypeAlias(alias) => &alias.name,
        // Why not collect the aliases of inline RBS: the sources of Ruby files give Steep only the
        // names of their classes and modules.
        Declaration::ClassAlias(alias) if alias.declared_in_ruby => return,
        Declaration::ClassAlias(alias) => &alias.new_name,
        Declaration::Constant(_) | Declaration::Global(_) => return,
    };
    names.insert(name.clone());
}

struct TypeNameValidator<'builder> {
    validator: Validator<'builder>,
}

impl TypeNameValidator<'_> {
    fn validate(&self, type_name: &TypeName) {
        match type_name.kind() {
            TypeNameKind::Class => self.validate_one_class(type_name),
            TypeNameKind::Interface => self.validate_one_interface(type_name),
            TypeNameKind::Alias => self.validate_one_alias(type_name),
        }
    }

    fn validate_one_class(&self, name: &TypeName) {
        let environment = self.validator.environment();
        if environment.class_declarations.contains_key(name) {
            self.validator
                .rescue_validation_errors(|| self.validate_one_class_declaration(name));
        } else if let Some(entry) = environment.class_alias_declarations.get(name) {
            self.validator
                .rescue_validation_errors(|| self.validator.validate_one_class_alias(entry));
        }
    }

    fn validate_one_class_declaration(&self, name: &TypeName) -> Result<(), RbsError> {
        let environment = self.validator.environment();
        let entry = &environment.class_declarations[name];
        let types = ModuleTypes::new(name, entry.type_parameters());
        for declaration in entry.declarations() {
            let is_deprecation_itself =
                annotations_helper::deprecated_annotation(declaration.annotations()).is_some();
            if !(declaration.declared_in_ruby() || is_deprecation_itself) {
                self.validator
                    .validate_type_name_deprecation(name, declaration.name_location().cloned());
            }
        }

        let definition = self.validator.definition_builder().build_instance(name)?;
        self.validator.with_context(types.instance_context(), || {
            self.validator.with_bounds(
                upper_bounds(self.validator.builder, &definition.type_parameters),
                || {
                    self.validator
                        .validate_instance_definition(name, &definition)?;
                    let ancestors = self
                        .validator
                        .definition_builder()
                        .ancestor_builder
                        .one_instance_ancestors(name)?;
                    for ancestor in ancestors.each_ancestor() {
                        let Ancestor::Instance {
                            name: ancestor_name,
                            source,
                            ..
                        } = ancestor
                        else {
                            continue;
                        };
                        self.validate_ancestor_application(name, ancestor)?;
                        let location = match source {
                            AncestorSource::Super => match entry.primary_declaration() {
                                ClassOrModuleDeclaration::Class(class)
                                    if class.declared_in_ruby =>
                                {
                                    None
                                }
                                ClassOrModuleDeclaration::Class(class) => class
                                    .super_class
                                    .as_ref()
                                    .and_then(|super_class| super_class.location.clone()),
                                ClassOrModuleDeclaration::Module(_) => None,
                            },
                            AncestorSource::Nothing => None,
                            AncestorSource::Member(location) => location.clone(),
                        };
                        if location.is_some() {
                            self.validator
                                .validate_type_name_deprecation(ancestor_name, location);
                        }
                    }
                    self.validate_definition_type(&definition)
                },
            )
        })?;

        let definition = self.validator.definition_builder().build_singleton(name)?;
        self.validator.with_context(types.singleton_context(), || {
            self.validator
                .validate_singleton_definition(name, &definition)?;
            let ancestors = self
                .validator
                .definition_builder()
                .ancestor_builder
                .one_singleton_ancestors(name)?;
            for ancestor in ancestors.each_ancestor() {
                self.validate_ancestor_application(name, ancestor)?;
            }
            self.validate_definition_type(&definition)
        })?;

        self.validator.validate_type_params(entry.type_parameters())
    }

    fn validate_ancestor_application(
        &self,
        name: &TypeName,
        ancestor: &Ancestor,
    ) -> Result<(), RbsError> {
        let Ancestor::Instance {
            name: ancestor_name,
            args,
            source,
        } = ancestor
        else {
            return Ok(());
        };
        if args.is_empty() {
            return Ok(());
        }
        let definition = if ancestor_name.kind() == TypeNameKind::Interface {
            self.validator
                .definition_builder()
                .build_interface(ancestor_name)?
        } else {
            self.validator
                .definition_builder()
                .build_instance(ancestor_name)?
        };
        let location = match source {
            AncestorSource::Super => {
                let entry = &self.validator.environment().class_declarations[name];
                let primary = entry.primary_declaration();
                match primary.super_class() {
                    Some(super_class) => super_class.location.clone(),
                    None => primary.name_location().cloned(),
                }
            }
            _ => source.location().cloned(),
        };
        self.validator.validate_type_application_constraints(
            ancestor_name,
            &definition.type_parameters,
            args,
            location,
        )?;
        for arg in args {
            self.validator.validate_type(arg)?;
        }
        Ok(())
    }

    fn validate_one_interface(&self, name: &TypeName) {
        self.validator
            .rescue_validation_errors(|| self.validate_one_interface_declaration(name));
    }

    fn validate_one_interface_declaration(&self, name: &TypeName) -> Result<(), RbsError> {
        let definition = self.validator.definition_builder().build_interface(name)?;
        self.validator
            .validate_type_params(&definition.type_parameters)?;
        let context = interface_context(name, &definition.type_parameters);
        self.validator.with_context(context, || {
            self.validator.with_bounds(
                upper_bounds(self.validator.builder, &definition.type_parameters),
                || {
                    self.validate_definition_type(&definition)?;
                    let ancestors = self
                        .validator
                        .definition_builder()
                        .ancestor_builder
                        .one_interface_ancestors(name)?;
                    for ancestor in ancestors.each_ancestor() {
                        let Ancestor::Instance {
                            name: ancestor_name,
                            args,
                            source,
                        } = ancestor
                        else {
                            continue;
                        };
                        let ancestor_definition = self
                            .validator
                            .definition_builder()
                            .build_interface(ancestor_name)?;
                        self.validator.validate_type_application_constraints(
                            ancestor_name,
                            &ancestor_definition.type_parameters,
                            args,
                            source.location().cloned(),
                        )?;
                    }
                    Ok(())
                },
            )
        })
    }

    fn validate_definition_type(&self, definition: &Definition) -> Result<(), RbsError> {
        for method in definition.methods.values() {
            if *method.defined_in() != definition.type_name {
                continue;
            }
            for method_type in method.method_types() {
                let bounds = upper_bounds(self.validator.builder, &method_type.type_parameters);
                self.validator.with_bounds(bounds, || {
                    for type_ in method_type.each_type() {
                        self.validator.validate_type(type_)?;
                    }
                    Ok::<(), RbsError>(())
                })?;
            }
        }
        for variable in definition
            .instance_variables
            .values()
            .chain(definition.class_variables.values())
        {
            if variable.declared_in == definition.type_name {
                self.validator.validate_type(&variable.type_)?;
            }
        }
        Ok(())
    }

    fn validate_one_alias(&self, name: &TypeName) {
        if let Some(entry) = self
            .validator
            .environment()
            .type_alias_declarations
            .get(name)
        {
            self.validator
                .validate_alias_in(entry, entry.context.last());
        }
    }
}
