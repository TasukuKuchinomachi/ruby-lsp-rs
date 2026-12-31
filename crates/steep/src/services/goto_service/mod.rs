mod location;
mod query;
mod target_lookup;

use rbs_definition::ast::TypeName;
use steep_interface::types::{Type, literal_back_type};

use crate::services::{
    goto_service::{query::QueryFinder, target_lookup::TargetLookup},
    type_check_service::TypeCheckService,
};

pub use location::{GotoError, GotoLocation};
pub use query::{QueryName, parse_name};

pub fn goto_of(service: &TypeCheckService) -> TargetLookup<'_> {
    TargetLookup {
        service,
        query_finder: QueryFinder {
            service,
            steep_version: service.steep_version(),
        },
    }
}

pub fn each_type_name(type_: &Type, names: &mut Vec<TypeName>) {
    match type_ {
        Type::NameInstance { name, .. }
        | Type::Alias { name, .. }
        | Type::Singleton(name)
        | Type::Interface { name, .. } => names.push(name.clone()),
        Type::Literal(literal) => {
            if let Type::NameInstance { name, .. } = literal_back_type(literal) {
                names.push(name);
            }
        }
        Type::Nil => names.push(TypeName::parse("::NilClass")),
        Type::Boolean => {
            names.push(TypeName::parse("::TrueClass"));
            names.push(TypeName::parse("::FalseClass"));
        }
        _ => {}
    }
    match type_ {
        Type::NameInstance { args, .. }
        | Type::Alias { args, .. }
        | Type::Interface { args, .. }
        | Type::Union(args)
        | Type::Intersection(args)
        | Type::Tuple(args) => {
            for child in args {
                each_type_name(child, names);
            }
        }
        Type::Record(elements) => {
            for element in elements {
                each_type_name(&element.type_, names);
            }
        }
        Type::Proc {
            function,
            block,
            self_type,
        } => {
            for child in function.each_type() {
                each_type_name(child, names);
            }
            if let Some(block) = block {
                for child in block.type_.each_type() {
                    each_type_name(child, names);
                }
            }
            if let Some(self_type) = self_type {
                let mut self_children = Vec::new();
                each_type_name_of_children(self_type, &mut self_children);
                names.extend(self_children);
            }
        }
        _ => {}
    }
}

fn each_type_name_of_children(type_: &Type, names: &mut Vec<TypeName>) {
    let mut children = Vec::new();
    each_type_name(type_, &mut children);
    let own = match type_ {
        Type::NameInstance { .. }
        | Type::Alias { .. }
        | Type::Singleton(_)
        | Type::Interface { .. }
        | Type::Literal(_)
        | Type::Nil => 1,
        Type::Boolean => 2,
        _ => 0,
    };
    names.extend(children.into_iter().skip(own));
}
