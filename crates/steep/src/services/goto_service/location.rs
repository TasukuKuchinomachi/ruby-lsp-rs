use std::path::PathBuf;

use rbs_definition::location::Location;

use crate::ruby::node::SourceRange;

#[derive(Clone, Debug)]
pub enum GotoLocation {
    Rbs(Location),
    Ruby { path: PathBuf, range: SourceRange },
}

impl GotoLocation {
    pub(super) fn same(&self, other: &GotoLocation) -> bool {
        match (self, other) {
            (GotoLocation::Rbs(left), GotoLocation::Rbs(right)) => {
                std::sync::Arc::ptr_eq(&left.buffer, &right.buffer) && left.same_range(right)
            }
            (
                GotoLocation::Ruby { path, range },
                GotoLocation::Ruby {
                    path: other_path,
                    range: other_range,
                },
            ) => path == other_path && range == other_range,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GotoError {
    UnknownNode,
    Runtime(String),
}

pub(super) fn runtime_error(name: &str) -> GotoError {
    GotoError::Runtime(name.to_string())
}
