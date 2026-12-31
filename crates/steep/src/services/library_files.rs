use std::path::{Path, PathBuf};

use rbs_definition::{
    collections::{HashSet, IndexMap},
    loader::RbsGem,
};
use steep_interface::steep_version::{LibraryFileExclusion, SteepVersion};

use crate::{
    environment_loader,
    project::{Project, Target},
};

pub struct LibraryFiles {
    files_by_target_name: IndexMap<String, Result<Vec<PathBuf>, String>>,
    paths_by_target_name: IndexMap<String, HashSet<PathBuf>>,
    steep_version: SteepVersion,
}

impl LibraryFiles {
    pub fn find(rbs_gem: &RbsGem, project: &Project, steep_version: SteepVersion) -> LibraryFiles {
        let files_by_target_name: IndexMap<String, Result<Vec<PathBuf>, String>> = project
            .targets
            .iter()
            .map(|target| {
                let files =
                    environment_loader::library_files(rbs_gem, project, project.options(target));
                (target.name.clone(), files)
            })
            .collect();
        let paths_by_target_name = files_by_target_name
            .iter()
            .map(|(name, files)| (name.clone(), files.iter().flatten().cloned().collect()))
            .collect();
        LibraryFiles {
            files_by_target_name,
            paths_by_target_name,
            steep_version,
        }
    }

    pub fn of_target(&self, target: &Target) -> Result<&[PathBuf], String> {
        match &self.files_by_target_name[&target.name] {
            Ok(files) => Ok(files),
            Err(error) => Err(error.clone()),
        }
    }

    pub fn is_signature_of_project(&self, project: &Project, path: &Path) -> bool {
        let absolute_path = project.absolute_path(path);
        match self.steep_version.library_file_exclusion() {
            LibraryFileExclusion::Nowhere => true,
            LibraryFileExclusion::FromEveryTarget => !self
                .paths_by_target_name
                .values()
                .any(|paths| paths.contains(&absolute_path)),
            LibraryFileExclusion::FromTargetOfLibrary => !project
                .target_for_signature_path(path)
                .is_some_and(|owner| self.is_library_of(&owner.name, &absolute_path)),
        }
    }

    pub fn loads_as_signature(&self, project: &Project, target_name: &str, path: &Path) -> bool {
        let is_library_of_target = match self.steep_version.library_file_exclusion() {
            LibraryFileExclusion::Nowhere | LibraryFileExclusion::FromEveryTarget => false,
            LibraryFileExclusion::FromTargetOfLibrary => {
                self.is_library_of(target_name, &project.absolute_path(path))
            }
        };
        !is_library_of_target && self.is_signature_of_project(project, path)
    }

    fn is_library_of(&self, target_name: &str, absolute_path: &Path) -> bool {
        self.paths_by_target_name
            .get(target_name)
            .is_some_and(|paths| paths.contains(absolute_path))
    }
}
