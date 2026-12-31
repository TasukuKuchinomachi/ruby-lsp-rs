use std::path::Path;

use rbs_definition::{
    ast::{Literal, Type as RbsType, TypeName},
    location::Location,
    parse::parse_type,
};
use steep_interface::{factory::type_1, types::Type};

use crate::{
    index::{rbs_index::MethodDeclaration, source_index::IndexedNode},
    method_name::MethodName,
    services::goto_service::{
        GotoError, GotoLocation, GotoService, Query, QueryName, QuerySource, unique_queries,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LocationSource {
    Rbs,
    Ruby,
}

const RBS: &[LocationSource] = &[LocationSource::Rbs];
const RUBY: &[LocationSource] = &[LocationSource::Ruby];
const RUBY_AND_RBS: &[LocationSource] = &[LocationSource::Ruby, LocationSource::Rbs];

pub struct GotoResolver<'goto> {
    pub goto: &'goto GotoService<'goto>,
}

impl GotoResolver<'_> {
    pub fn definition(&self, path: &Path, position: usize) -> Result<Vec<GotoLocation>, GotoError> {
        let locations = self
            .queries(path, position)?
            .iter()
            .flat_map(|query| match query {
                Query::Constant { name, from } => {
                    self.name_locations(name, Self::other_side(*from))
                }
                Query::Method { name, from } => {
                    self.method_locations(name, Self::other_side(*from))
                }
                Query::TypeName { name } => self.name_locations(name, RBS),
            })
            .collect();
        Ok(self.unique_by_place(locations))
    }

    pub fn implementation(
        &self,
        path: &Path,
        position: usize,
    ) -> Result<Vec<GotoLocation>, GotoError> {
        let locations = self
            .queries(path, position)?
            .iter()
            .flat_map(|query| match query {
                Query::Constant { name, .. } | Query::TypeName { name } => {
                    self.name_locations(name, RUBY)
                }
                Query::Method { name, .. } => self.method_locations(name, RUBY),
            })
            .collect();
        Ok(self.unique_by_place(locations))
    }

    pub fn type_definition(
        &self,
        path: &Path,
        position: usize,
    ) -> Result<Vec<GotoLocation>, GotoError> {
        // Steep fails to answer any kind of jump when it cannot find the symbol.
        self.queries(path, position)?;
        let service = &self.goto.service;
        let is_ruby = service.project.target_for_source_path(path).is_some()
            || service
                .project
                .target_for_inline_source_path(path)
                .is_some();
        let is_inline_type_name = service.inline_type_name_at(path, position).is_some();
        let node_type = (is_ruby && !is_inline_type_name)
            .then(|| self.goto.service.type_check_at(path, position))
            .flatten()
            .and_then(|checked| {
                let nodes = checked.source.find_nodes(position)?;
                checked.typing.type_of(nodes.first()?.id)
            });
        let locations = node_type
            .iter()
            .flat_map(written_type_names)
            .flat_map(|name| self.name_locations(&name, RBS))
            .collect();
        Ok(self.unique_by_place(locations))
    }

    pub fn query_definition(&self, name: &QueryName) -> Vec<GotoLocation> {
        self.unique_by_place(match name {
            QueryName::TypeName(name) => self.name_locations(name, RUBY_AND_RBS),
            QueryName::Method(name) => self.method_locations(name, RUBY_AND_RBS),
        })
    }

    fn queries(&self, path: &Path, position: usize) -> Result<Vec<Query>, GotoError> {
        Ok(unique_queries(last_names(
            self.goto.query_at(path, position)?,
        )))
    }

    // Why not compare the buffers as GotoService does: each target loads its own copy of the
    // same signature file, and a target that loads it as a library names it by its absolute path.
    fn unique_by_place(&self, locations: Vec<GotoLocation>) -> Vec<GotoLocation> {
        let is_same_place = |left: &GotoLocation, right: &GotoLocation| match (left, right) {
            (GotoLocation::Rbs(left), GotoLocation::Rbs(right)) => {
                self.goto.is_same_place(left, right)
            }
            (
                GotoLocation::Ruby { path, range },
                GotoLocation::Ruby {
                    path: other_path,
                    range: other_range,
                },
            ) => path == other_path && range == other_range,
            _ => false,
        };
        let mut unique: Vec<GotoLocation> = Vec::new();
        for location in locations {
            if !unique
                .iter()
                .any(|existing| is_same_place(existing, &location))
            {
                unique.push(location);
            }
        }
        unique
    }

    fn other_side(from: QuerySource) -> &'static [LocationSource] {
        match from {
            QuerySource::Ruby => RBS,
            QuerySource::Rbs => RUBY,
        }
    }

    fn name_locations(&self, name: &TypeName, sources: &[LocationSource]) -> Vec<GotoLocation> {
        sources
            .iter()
            .flat_map(|source| match source {
                LocationSource::Rbs => self.name_locations_in_rbs(name),
                LocationSource::Ruby => self.name_locations_in_ruby(name),
            })
            .collect()
    }

    fn method_locations(&self, name: &MethodName, sources: &[LocationSource]) -> Vec<GotoLocation> {
        let locations_of = |name: &MethodName| -> Vec<GotoLocation> {
            sources
                .iter()
                .flat_map(|source| match source {
                    LocationSource::Rbs => self.method_locations_in_rbs(name),
                    LocationSource::Ruby => self.method_locations_in_ruby(name),
                })
                .collect()
        };
        let locations = locations_of(name);
        let is_new = name.is_singleton() && name.method_name() == "new";
        if locations.is_empty() && is_new {
            return locations_of(&MethodName::instance(
                name.type_name().clone(),
                "initialize",
            ));
        }
        locations
    }

    fn name_locations_in_rbs(&self, name: &TypeName) -> Vec<GotoLocation> {
        self.goto
            .service
            .signature_services
            .values()
            .filter_map(|service| service.latest_signatures())
            .flat_map(|signatures| {
                let index = signatures.rbs_index();
                let constants = index
                    .constant_index
                    .get(name)
                    .into_iter()
                    .flatten()
                    .filter_map(|constant| constant.name_location.clone());
                index
                    .type_declarations(name)
                    .iter()
                    .filter_map(|declaration| declaration.name_location().cloned())
                    .chain(constants)
                    .collect::<Vec<Location>>()
            })
            .map(GotoLocation::Rbs)
            .collect()
    }

    fn method_locations_in_rbs(&self, name: &MethodName) -> Vec<GotoLocation> {
        self.goto
            .service
            .signature_services
            .values()
            .filter_map(|service| service.latest_signatures())
            .flat_map(|signatures| signatures.rbs_index().method_declarations(name))
            .filter_map(MethodDeclaration::name_location)
            .cloned()
            .map(GotoLocation::Rbs)
            .collect()
    }

    fn name_locations_in_ruby(&self, name: &TypeName) -> Vec<GotoLocation> {
        self.goto
            .service
            .source_files
            .iter()
            .filter_map(|(path, file)| {
                let entry = file.source_index.as_ref()?.constant_entry(name)?;
                Some((path, &entry.definitions))
            })
            .flat_map(|(path, definitions)| {
                definitions
                    .iter()
                    .filter_map(IndexedNode::constant_name_range)
                    .map(|range| GotoLocation::Ruby {
                        path: path.clone(),
                        range,
                    })
            })
            .collect()
    }

    fn method_locations_in_ruby(&self, name: &MethodName) -> Vec<GotoLocation> {
        self.goto
            .service
            .source_files
            .iter()
            .filter_map(|(path, file)| {
                let entry = file.source_index.as_ref()?.method_entry(name)?;
                Some((path, &entry.definitions))
            })
            .flat_map(|(path, definitions)| {
                definitions
                    .iter()
                    .filter_map(|node| node.location.name)
                    .map(|range| GotoLocation::Ruby {
                        path: path.clone(),
                        range,
                    })
            })
            .collect()
    }
}

// Why not keep the names of every target: Steep has one place for a constant and one for a
// type name, and each target that loads the signature file overwrites them.
fn last_names(queries: Vec<Query>) -> Vec<Query> {
    let last_constant = queries
        .iter()
        .rposition(|query| matches!(query, Query::Constant { .. }));
    let last_type_name = queries
        .iter()
        .rposition(|query| matches!(query, Query::TypeName { .. }));
    queries
        .into_iter()
        .enumerate()
        .filter(|(index, query)| match query {
            Query::Constant { .. } => last_constant == Some(*index),
            Query::TypeName { .. } => last_type_name == Some(*index),
            Query::Method { .. } => true,
        })
        .map(|(_, query)| query)
        .collect()
}

// Why not collect the names from the type itself: Steep parses the type written as RBS,
// and has no names for a type that RBS cannot parse, as `void | nil`.
fn written_type_names(type_: &Type) -> Vec<TypeName> {
    let mut names = Vec::new();
    if let Ok(Some(parsed)) = parse_type(&type_1(type_).to_string()) {
        collect_type_names(&parsed.type_, &mut names);
    }
    names
}

fn collect_type_names(type_: &RbsType, names: &mut Vec<TypeName>) {
    let own_names: Vec<TypeName> = match type_ {
        RbsType::ClassInstance { name, .. }
        | RbsType::ClassSingleton { name, .. }
        | RbsType::Interface { name, .. }
        | RbsType::Alias { name, .. } => {
            if name.is_absolute() {
                vec![name.clone()]
            } else {
                Vec::new()
            }
        }
        RbsType::Literal(literal) => vec![TypeName::parse(match literal {
            Literal::Integer(_) => "::Integer",
            Literal::String(_) => "::String",
            Literal::Symbol(_) => "::Symbol",
            Literal::Bool(true) => "::TrueClass",
            Literal::Bool(false) => "::FalseClass",
        })],
        RbsType::Nil => vec![TypeName::parse("::NilClass")],
        RbsType::Bool => vec![
            TypeName::parse("::TrueClass"),
            TypeName::parse("::FalseClass"),
        ],
        _ => Vec::new(),
    };
    for name in own_names {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    for child in type_.each_type() {
        collect_type_names(child, names);
    }
}
