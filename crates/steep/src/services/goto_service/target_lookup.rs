use std::path::Path;

use rbs_definition::{
    ast::{ClassDeclaration, Declaration, Member, TypeName},
    environment::ConstantEntry,
    rbs_version::RbsVersion,
};

use crate::{
    method_name::MethodName,
    services::goto_service::{
        Goto, each_type_name,
        location::{GotoError, GotoLocation, runtime_error},
        query::{Query, QueryFinder, QueryName, QuerySource, unique_queries},
    },
    services::type_check_service::TypeCheckService,
};

pub struct TargetLookup<'service> {
    pub service: &'service TypeCheckService,
    pub query_finder: QueryFinder<'service>,
}

impl Goto for TargetLookup<'_> {
    fn definition(&self, path: &Path, position: usize) -> Result<Vec<GotoLocation>, GotoError> {
        let mut locations = Vec::new();
        for query in unique_queries(self.query_finder.queries_at(path, position)?) {
            match query {
                Query::Constant { name, from } => {
                    if from == QuerySource::Ruby {
                        self.constant_definition_in_rbs(&name, &mut locations);
                    }
                    if from == QuerySource::Rbs {
                        self.constant_definition_in_ruby(&name, &mut locations)?;
                    }
                }
                Query::Method { name, from } => self.method_locations(
                    &name,
                    from == QuerySource::Rbs,
                    from == QuerySource::Ruby,
                    &mut locations,
                )?,
                Query::TypeName { name } => self.type_name_locations(&name, &mut locations),
            }
        }
        Ok(unique(locations))
    }

    fn query_definition(&self, name: &QueryName) -> Result<Vec<GotoLocation>, GotoError> {
        let mut locations = Vec::new();
        match name {
            QueryName::TypeName(name) => {
                self.constant_definition_in_rbs(name, &mut locations);
                self.constant_definition_in_ruby(name, &mut locations)?;
                self.interface_and_type_alias_locations(name, &mut locations);
            }
            QueryName::Method(name) => self.method_locations(name, true, true, &mut locations)?,
        }
        Ok(unique(locations))
    }

    fn implementation(&self, path: &Path, position: usize) -> Result<Vec<GotoLocation>, GotoError> {
        let mut locations = Vec::new();
        for query in unique_queries(self.query_finder.queries_at(path, position)?) {
            match query {
                Query::Constant { name, .. } | Query::TypeName { name } => {
                    self.constant_definition_in_ruby(&name, &mut locations)?
                }
                Query::Method { name, .. } => {
                    self.method_locations(&name, true, false, &mut locations)?
                }
            }
        }
        Ok(unique(locations))
    }

    fn type_definition(
        &self,
        path: &Path,
        position: usize,
    ) -> Result<Vec<GotoLocation>, GotoError> {
        let project = &self.service.project;
        if project.target_for_source_path(path).is_none()
            && project.target_for_signature_path(path).is_none()
            && project.target_for_inline_source_path(path).is_none()
        {
            return Ok(Vec::new());
        }
        if !self.service.source_files.contains_key(path) {
            return Err(runtime_error("KeyError"));
        }
        let Some(checked) = self.service.type_check_at(path, position) else {
            return Ok(Vec::new());
        };
        let Some(node) = checked
            .source
            .find_nodes(position)
            .and_then(|nodes| nodes.first().cloned())
        else {
            return Ok(Vec::new());
        };
        let type_ = checked
            .typing
            .type_of(node.id)
            .ok_or(GotoError::UnknownNode)?;
        let mut names = Vec::new();
        each_type_name(&type_, &mut names);
        let mut unique_names: Vec<TypeName> = Vec::new();
        for name in names {
            if !unique_names.contains(&name) {
                unique_names.push(name);
            }
        }
        let mut locations = Vec::new();
        for name in unique_names {
            self.type_name_locations(&name, &mut locations);
        }
        Ok(unique(locations))
    }
}

impl TargetLookup<'_> {
    fn interface_and_type_alias_locations(
        &self,
        name: &TypeName,
        locations: &mut Vec<GotoLocation>,
    ) {
        for target in &self.service.project.targets {
            let Some(environment) =
                self.service.signature_services[&target.name].latest_environment()
            else {
                continue;
            };
            if let Some(entry) = environment.interface_declarations.get(name)
                && let Some(location) = &entry.declaration.name_location
            {
                locations.push(GotoLocation::Rbs(location.clone()));
            }
            if let Some(entry) = environment.type_alias_declarations.get(name)
                && let Some(location) = &entry.declaration.name_location
            {
                locations.push(GotoLocation::Rbs(location.clone()));
            }
        }
    }

    fn constant_definition_in_rbs(&self, name: &TypeName, locations: &mut Vec<GotoLocation>) {
        for target in &self.service.project.targets {
            let Some(environment) =
                self.service.signature_services[&target.name].latest_environment()
            else {
                continue;
            };
            match environment.constant_entry(name) {
                Some(ConstantEntry::Constant(entry)) => {
                    if let Some(location) = &entry.declaration.name_location {
                        locations.push(GotoLocation::Rbs(location.clone()));
                    }
                }
                Some(ConstantEntry::Class(entry)) => {
                    for declaration in entry.declarations() {
                        if let Some(location) = declaration.name_location() {
                            locations.push(GotoLocation::Rbs(location.clone()));
                        }
                    }
                }
                Some(ConstantEntry::ClassAlias(entry)) => {
                    if let Some(location) = &entry.declaration.new_name_location {
                        locations.push(GotoLocation::Rbs(location.clone()));
                    }
                }
                None => {}
            }
        }
    }

    fn source_target_for_definition(&self, path: &Path) -> Result<bool, GotoError> {
        if self.service.project.target_for_source_path(path).is_some() {
            return Ok(true);
        }
        if self
            .query_finder
            .steep_version
            .skips_inline_sources_in_ruby_definitions()
        {
            Ok(false)
        } else {
            Err(runtime_error("RuntimeError"))
        }
    }

    fn constant_definition_in_ruby(
        &self,
        name: &TypeName,
        locations: &mut Vec<GotoLocation>,
    ) -> Result<(), GotoError> {
        for (path, file) in &self.service.source_files {
            let Some(index) = &file.source_index else {
                continue;
            };
            if !self.source_target_for_definition(path)? {
                continue;
            }
            let Some(entry) = index.constant_entry(name) else {
                continue;
            };
            for node in &entry.definitions {
                if let Some(range) = node.constant_name_range() {
                    locations.push(GotoLocation::Ruby {
                        path: path.clone(),
                        range,
                    });
                }
            }
        }
        Ok(())
    }

    fn method_locations(
        &self,
        name: &MethodName,
        in_ruby: bool,
        in_rbs: bool,
        locations: &mut Vec<GotoLocation>,
    ) -> Result<(), GotoError> {
        let initialize = match name {
            MethodName::Singleton {
                type_name,
                method_name,
            } if method_name == "new" => {
                Some(MethodName::instance(type_name.clone(), "initialize"))
            }
            _ => None,
        };
        if in_ruby {
            for (path, file) in &self.service.source_files {
                let Some(index) = &file.source_index else {
                    continue;
                };
                if !self.source_target_for_definition(path)? {
                    continue;
                }
                let mut definitions = index
                    .method_entry(name)
                    .map(|entry| entry.definitions.clone())
                    .unwrap_or_default();
                if definitions.is_empty()
                    && let Some(initialize) = &initialize
                {
                    definitions = index
                        .method_entry(initialize)
                        .map(|entry| entry.definitions.clone())
                        .unwrap_or_default();
                }
                for node in definitions {
                    if matches!(node.type_, "def" | "defs")
                        && let Some(range) = node.location.name
                    {
                        locations.push(GotoLocation::Ruby {
                            path: path.clone(),
                            range,
                        });
                    }
                }
            }
        }
        if in_rbs {
            for target in &self.service.project.targets {
                let Some(signatures) =
                    self.service.signature_services[&target.name].latest_signatures()
                else {
                    continue;
                };
                let index = signatures.rbs_index();
                let mut declarations = index.method_declarations(name);
                if declarations.is_empty()
                    && let Some(initialize) = &initialize
                {
                    declarations = index.method_declarations(initialize);
                }
                for declaration in declarations {
                    if let Some(location) = declaration.name_location() {
                        locations.push(GotoLocation::Rbs(location.clone()));
                    }
                }
            }
        }
        Ok(())
    }

    fn type_name_locations(&self, name: &TypeName, locations: &mut Vec<GotoLocation>) {
        for target in &self.service.project.targets {
            let Some(signatures) =
                self.service.signature_services[&target.name].latest_signatures()
            else {
                continue;
            };
            let rbs_version = signatures.environment.rbs_version;
            // Why not push every declaration: the index of Steep is a set.
            let mut declarations_of_target: Vec<&Declaration> = Vec::new();
            for declaration in signatures.rbs_index().type_declarations(name) {
                if !declarations_of_target
                    .iter()
                    .any(|existing| is_same_element(existing, declaration, rbs_version))
                {
                    declarations_of_target.push(declaration);
                }
            }
            locations.extend(
                declarations_of_target
                    .into_iter()
                    .filter_map(|declaration| declaration.name_location().cloned())
                    .map(GotoLocation::Rbs),
            );
        }
    }
}

fn unique(locations: Vec<GotoLocation>) -> Vec<GotoLocation> {
    let mut unique: Vec<GotoLocation> = Vec::new();
    for location in locations {
        if !unique.iter().any(|existing| existing.same(&location)) {
            unique.push(location);
        }
    }
    unique
}

// Why not take a method as equal to the same method: its types have no hash of their own in rbs,
// so the set of Steep keeps every declaration that has one. The declarations of inline RBS have
// no equality in rbs either.
fn is_same_element(left: &Declaration, right: &Declaration, rbs_version: RbsVersion) -> bool {
    let has_same_members = |left: &[Member], right: &[Member]| {
        left.len() == right.len()
            && left
                .iter()
                .zip(right)
                .all(|(left, right)| is_same_member(left, right, rbs_version))
    };
    match (left, right) {
        (Declaration::Class(left), Declaration::Class(right)) => {
            let super_class_of = |class: &ClassDeclaration| {
                class
                    .super_class
                    .as_ref()
                    .map(|super_class| (super_class.name.clone(), super_class.args.clone()))
            };
            !(left.declared_in_ruby || right.declared_in_ruby)
                && left.name == right.name
                && left.type_parameters == right.type_parameters
                && super_class_of(left) == super_class_of(right)
                && has_same_members(&left.members, &right.members)
        }
        (Declaration::Module(left), Declaration::Module(right)) => {
            let has_same_self_types = left.self_types.len() == right.self_types.len()
                && left
                    .self_types
                    .iter()
                    .zip(&right.self_types)
                    .all(|(left, right)| left.same_type(right));
            let compares_self_types = left.self_types.is_empty()
                || rbs_version.deduplicates_module_self_types_with_locations();
            !(left.declared_in_ruby || right.declared_in_ruby)
                && left.name == right.name
                && left.type_parameters == right.type_parameters
                && compares_self_types
                && has_same_self_types
                && has_same_members(&left.members, &right.members)
        }
        _ => false,
    }
}

fn is_same_member(left: &Member, right: &Member, rbs_version: RbsVersion) -> bool {
    match (left, right) {
        (Member::Attribute(left), Member::Attribute(right)) => {
            left.attribute_kind == right.attribute_kind
                && left.name == right.name
                && left.type_ == right.type_
                && left.instance_variable == right.instance_variable
                && left.kind == right.kind
                && left.visibility == right.visibility
        }
        (Member::Alias(left), Member::Alias(right)) => {
            left.new_name == right.new_name
                && left.old_name == right.old_name
                && left.kind == right.kind
        }
        (Member::Mixin(left), Member::Mixin(right)) => {
            left.mixin_kind == right.mixin_kind
                && left.name == right.name
                && left.args == right.args
        }
        (Member::Variable(left), Member::Variable(right)) => {
            left.variable_kind == right.variable_kind
                && left.name == right.name
                && left.type_ == right.type_
        }
        (Member::Visibility(left), Member::Visibility(right)) => left == right,
        (Member::Declaration(left), Member::Declaration(right)) => {
            is_same_element(left, right, rbs_version)
        }
        _ => false,
    }
}
