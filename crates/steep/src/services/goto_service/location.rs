use std::path::{Path, PathBuf};

use rbs_definition::location::Location;

use crate::{project::Project, ruby::node::SourceRange};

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

// Why not compare the buffers: each target loads its own copy of the same signature file, and a
// target that loads it as a library names it by its absolute path.
pub(super) fn is_same_place(project: &Project, left: &Location, right: &Location) -> bool {
    left.start() == right.start()
        && left.end() == right.end()
        && project.absolute_path(Path::new(left.name()))
            == project.absolute_path(Path::new(right.name()))
}
