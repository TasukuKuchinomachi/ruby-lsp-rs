use std::path::Path;

use rbs_definition::{
    ast::{Declaration, Member, MemberKind, MethodKind, Type as RbsType, TypeName},
    definition_builder::DefinitionMember,
};
use steep_interface::steep_version::SteepVersion;

use crate::{
    locator::{self, RubyResult},
    method_name::MethodName,
    rbs_locator::{self, Component, Key},
    ruby::node::SourceRange,
    services::{
        goto_service::location::{GotoError, runtime_error},
        type_check_service::{TypeCheckService, TypeCheckedSource},
    },
    type_inference::{constant_env::nesting_names, method_call::MethodCallKind},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuerySource {
    Ruby,
    Rbs,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Query {
    Constant { name: TypeName, from: QuerySource },
    Method { name: MethodName, from: QuerySource },
    TypeName { name: TypeName },
}

pub(super) fn unique_queries(queries: Vec<Query>) -> Vec<Query> {
    let mut unique: Vec<Query> = Vec::new();
    for query in queries {
        if !unique.contains(&query) {
            unique.push(query);
        }
    }
    unique
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueryName {
    TypeName(TypeName),
    Method(MethodName),
}

fn parse_type_name(string: &str) -> Option<TypeName> {
    let string = if string.starts_with("::") {
        string.to_string()
    } else {
        format!("::{string}")
    };
    let type_name = TypeName::parse(&string);
    (!type_name.name.is_empty()).then_some(type_name)
}

fn find_singleton_method_dot(string: &str) -> Option<usize> {
    let characters: Vec<(usize, char)> = string.char_indices().collect();
    (1..characters.len()).rev().find_map(|index| {
        let (position, character) = characters[index];
        let previous = characters[index - 1].1;
        (character == '.' && previous != '.' && previous != ':').then_some(position)
    })
}

pub fn parse_name(string: &str) -> Option<QueryName> {
    if string.is_empty() {
        return None;
    }
    if let Some(index) = string.find('#') {
        let (type_part, method_part) = (&string[..index], &string[index + 1..]);
        if type_part.is_empty() || method_part.is_empty() {
            return None;
        }
        return Some(QueryName::Method(MethodName::instance(
            parse_type_name(type_part)?,
            method_part,
        )));
    }
    if let Some(index) = find_singleton_method_dot(string) {
        let (type_part, method_part) = (&string[..index], &string[index + 1..]);
        if type_part.is_empty() || method_part.is_empty() {
            return None;
        }
        return Some(QueryName::Method(MethodName::singleton(
            parse_type_name(type_part)?,
            method_part,
        )));
    }
    parse_type_name(string).map(QueryName::TypeName)
}

pub struct QueryFinder<'service> {
    pub service: &'service TypeCheckService,
    pub steep_version: SteepVersion,
}

impl QueryFinder<'_> {
    pub fn queries_at(&self, path: &Path, position: usize) -> Result<Vec<Query>, GotoError> {
        let project = &self.service.project;
        let mut queries = Vec::new();
        if project.target_for_inline_source_path(path).is_some() {
            if let Some((name, _)) = self.service.inline_type_name_at(path, position) {
                queries.push(Query::TypeName { name });
            }
            if queries.is_empty() {
                if !self.service.source_files.contains_key(path) {
                    return Ok(Vec::new());
                }
                if let Some(checked) = self.service.type_check_at(path, position) {
                    queries.extend(self.query_at_implementation(&checked, position)?);
                }
            }
        } else if project.target_for_source_path(path).is_some() {
            if !self.service.source_files.contains_key(path) {
                return Ok(Vec::new());
            }
            if let Some(checked) = self.service.type_check_at(path, position) {
                queries.extend(self.query_at_implementation(&checked, position)?);
            }
        } else {
            let target_names = self.service.signature_file_targets(path);
            for target_name in target_names {
                let Some(environment) =
                    self.service.signature_services[&target_name].latest_environment()
                else {
                    continue;
                };
                let absolute_path = project.absolute_path(path);
                let source = environment
                    .sources
                    .iter()
                    .find(|source| source.path == absolute_path || source.path == path);
                let Some(source) = source else {
                    self.missing_symbol("RuntimeError")?;
                    continue;
                };
                let locator = rbs_locator::Locator::new(&source.directives, &source.declarations);
                let (key, components) = locator.find(position);
                let Some(head) = components.first() else {
                    self.missing_symbol("RuntimeError")?;
                    continue;
                };
                if key != Some(Key::Name) {
                    continue;
                }
                match head {
                    Component::Declaration(Declaration::Class(class)) => {
                        queries.push(Query::Constant {
                            name: class.name.clone(),
                            from: QuerySource::Rbs,
                        })
                    }
                    Component::Declaration(Declaration::Module(module)) => {
                        queries.push(Query::Constant {
                            name: module.name.clone(),
                            from: QuerySource::Rbs,
                        })
                    }
                    Component::Declaration(Declaration::Constant(constant)) => {
                        queries.push(Query::Constant {
                            name: constant.name.clone(),
                            from: QuerySource::Rbs,
                        })
                    }
                    Component::Member(Member::MethodDefinition(definition)) => {
                        let type_name = match components.get(1) {
                            Some(Component::Declaration(Declaration::Class(class))) => &class.name,
                            Some(Component::Declaration(Declaration::Module(module))) => {
                                &module.name
                            }
                            Some(Component::Declaration(Declaration::Interface(interface))) => {
                                &interface.name
                            }
                            _ => return Err(runtime_error("NoMethodError")),
                        };
                        if matches!(
                            definition.kind,
                            MethodKind::Instance | MethodKind::SingletonInstance
                        ) {
                            queries.push(Query::Method {
                                name: MethodName::instance(type_name.clone(), &definition.name),
                                from: QuerySource::Rbs,
                            });
                        }
                        if matches!(
                            definition.kind,
                            MethodKind::Singleton | MethodKind::SingletonInstance
                        ) {
                            queries.push(Query::Method {
                                name: MethodName::singleton(type_name.clone(), &definition.name),
                                from: QuerySource::Rbs,
                            });
                        }
                    }
                    Component::Member(Member::Mixin(mixin)) => queries.push(Query::TypeName {
                        name: mixin.name.clone(),
                    }),
                    Component::Type(
                        RbsType::ClassInstance { name, .. }
                        | RbsType::ClassSingleton { name, .. }
                        | RbsType::Interface { name, .. }
                        | RbsType::Alias { name, .. },
                    ) => queries.push(Query::TypeName { name: name.clone() }),
                    Component::Super(super_class) => queries.push(Query::TypeName {
                        name: super_class.name.clone(),
                    }),
                    Component::ModuleSelf(self_type) => queries.push(Query::TypeName {
                        name: self_type.name().clone(),
                    }),
                    _ => {}
                }
            }
        }
        Ok(queries)
    }

    fn is_cursor_in(
        &self,
        location: Option<SourceRange>,
        position: usize,
    ) -> Result<bool, GotoError> {
        match location {
            Some(location) => Ok(location.begin_pos <= position && position <= location.end_pos),
            None => self.missing_symbol("NoMethodError").map(|()| false),
        }
    }

    fn missing_symbol(&self, exception: &str) -> Result<(), GotoError> {
        if self.steep_version.answers_goto_without_symbol() {
            Ok(())
        } else {
            Err(runtime_error(exception))
        }
    }

    fn query_at_implementation(
        &self,
        checked: &TypeCheckedSource,
        position: usize,
    ) -> Result<Vec<Query>, GotoError> {
        let mut queries = Vec::new();
        let typing = &checked.typing;
        let locator = locator::Ruby::new(&checked.source);
        match locator.find(position) {
            Some(RubyResult::Node(result)) => {
                let node = &result.node;
                match node.type_ {
                    "const" | "casgn" => {
                        if self.is_cursor_in(node.location.name, position)?
                            && let Some(name) = typing.source_index().reference(node.id).cloned()
                        {
                            queries.push(Query::Constant {
                                name,
                                from: QuerySource::Ruby,
                            });
                        }
                    }
                    "def" | "defs" => {
                        if self.is_cursor_in(node.location.name, position)?
                            && let Some(context) = typing.cursor_context().context()
                            && let Some(method_context) = &context.method_context
                            && let Some(method) = &method_context.method
                        {
                            let method_name = method_context.name.clone().unwrap_or_default();
                            for definition in &method.defs {
                                let singleton = match &definition.member {
                                    // Why not take the kind of a method in inline RBS: Steep looks only at the
                                    // members of RBS files here, and takes every other one as an instance method.
                                    DefinitionMember::MethodDefinition(member) => {
                                        !member.declared_in_ruby
                                            && matches!(
                                                member.kind,
                                                MethodKind::Singleton
                                                    | MethodKind::SingletonInstance
                                            )
                                    }
                                    DefinitionMember::Attribute(member) => {
                                        member.kind == MemberKind::Singleton
                                    }
                                };
                                let name = if singleton {
                                    MethodName::singleton(
                                        definition.defined_in.clone(),
                                        method_name.clone(),
                                    )
                                } else {
                                    MethodName::instance(
                                        definition.defined_in.clone(),
                                        method_name.clone(),
                                    )
                                };
                                queries.push(Query::Method {
                                    name,
                                    from: QuerySource::Ruby,
                                });
                            }
                        }
                    }
                    "send" if self.is_cursor_in(node.location.selector, position)? => {
                        let block_types: &[&str] = if self
                            .steep_version
                            .goes_to_method_from_call_with_numbered_block()
                        {
                            &["block", "numblock", "itblock"]
                        } else {
                            &["block"]
                        };
                        let call_node = match result.parents.first() {
                            Some(parent)
                                if block_types.contains(&parent.type_)
                                    && parent.child_node(0).is_some_and(|child| child == node) =>
                            {
                                parent.clone()
                            }
                            _ => node.clone(),
                        };
                        let call = typing.call_of(call_node.id).ok_or(GotoError::UnknownNode)?;
                        if let MethodCallKind::Typed { .. }
                        | MethodCallKind::Special { .. }
                        | MethodCallKind::Error { .. } = call.kind
                        {
                            for declaration in &call.method_decls {
                                queries.push(Query::Method {
                                    name: declaration.name(),
                                    from: QuerySource::Ruby,
                                });
                            }
                        }
                    }
                    _ => {}
                }
            }
            Some(RubyResult::TypeAssertion { assertion, .. }) => {
                let cursor_context = typing.cursor_context();
                let context = cursor_context
                    .context()
                    .ok_or_else(|| runtime_error("RuntimeError"))?;
                let nesting = nesting_names(&context.module_context.nesting);
                if let Some(rbs_type) = assertion
                    .rbs_type(&nesting, &checked.checker)
                    .ok()
                    .flatten()
                    && let Some((name, _)) = locator::type_name_at(position, &rbs_type)
                {
                    queries.push(Query::TypeName { name });
                }
            }
            Some(RubyResult::TypeApplication { application, .. }) => {
                let cursor_context = typing.cursor_context();
                let context = cursor_context
                    .context()
                    .ok_or_else(|| runtime_error("RuntimeError"))?;
                let nesting = nesting_names(&context.module_context.nesting);
                if let Ok(types) = application.rbs_types(&nesting, &checked.checker) {
                    for rbs_type in types {
                        if rbs_type.location.begin_pos <= position
                            && position <= rbs_type.location.end_pos
                        {
                            if let Some((name, _)) = locator::type_name_at(position, &rbs_type) {
                                queries.push(Query::TypeName { name });
                            }
                            break;
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(queries)
    }
}
