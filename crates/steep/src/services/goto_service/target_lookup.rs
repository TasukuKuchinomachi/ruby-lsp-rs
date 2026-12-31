use std::path::Path;

use rbs_definition::{ast::TypeName, environment::ConstantEntry, location::Location};

use crate::{
    method_name::MethodName,
    services::goto_service::{
        Goto, each_type_name,
        location::{GotoError, GotoLocation, is_same_place, runtime_error},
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
            // Why not push every declaration: the index of Steep is a set, and the declarations
            // are equal when a target loads one file both as a signature and as a library.
            // Steep also takes equal declarations of two files as one, and answers only the first.
            let mut locations_of_target: Vec<&Location> = Vec::new();
            for location in signatures
                .rbs_index()
                .type_declarations(name)
                .iter()
                .filter_map(|declaration| declaration.name_location())
            {
                if !locations_of_target
                    .iter()
                    .any(|existing| is_same_place(&self.service.project, existing, location))
                {
                    locations_of_target.push(location);
                }
            }
            locations.extend(
                locations_of_target
                    .into_iter()
                    .cloned()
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
