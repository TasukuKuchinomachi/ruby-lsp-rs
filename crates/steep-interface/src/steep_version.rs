use std::fmt;

use rbs_definition::{loader::RbsGem, rbs_version::RbsVersion};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SteepVersion {
    Version2_0_0,
    Version2_1_0,
    Version2_2_0,
    #[default]
    Version2_2_1,
}

impl SteepVersion {
    pub const ALL: [SteepVersion; 4] = [
        SteepVersion::Version2_0_0,
        SteepVersion::Version2_1_0,
        SteepVersion::Version2_2_0,
        SteepVersion::Version2_2_1,
    ];

    pub fn parse(version: &str) -> Option<SteepVersion> {
        SteepVersion::ALL
            .into_iter()
            .find(|candidate| candidate.name() == version)
    }

    pub fn name(self) -> &'static str {
        match self {
            SteepVersion::Version2_0_0 => "2.0.0",
            SteepVersion::Version2_1_0 => "2.1.0",
            SteepVersion::Version2_2_0 => "2.2.0",
            SteepVersion::Version2_2_1 => "2.2.1",
        }
    }

    pub fn oldest_rbs_version(self) -> RbsVersion {
        match self {
            SteepVersion::Version2_0_0 => RbsVersion::Version4_1,
            SteepVersion::Version2_1_0 => RbsVersion::Version4_2,
            SteepVersion::Version2_2_0 | SteepVersion::Version2_2_1 => RbsVersion::Version4_3,
        }
    }

    pub fn check_rbs_gem(self, rbs_gem: &RbsGem) -> Result<(), String> {
        if rbs_gem.version >= self.oldest_rbs_version() {
            return Ok(());
        }
        Err(format!(
            "Steep {self} requires rbs {} or later, but {} is rbs {}; choose the rbs gem with --rbs-version, or Steep with --steep-version",
            self.oldest_rbs_version(),
            rbs_gem.directory.display(),
            rbs_gem.release.as_deref().unwrap_or(rbs_gem.version.name())
        ))
    }

    pub fn goes_to_method_from_call_with_numbered_block(self) -> bool {
        self >= SteepVersion::Version2_1_0
    }

    pub fn skips_goto_in_files_of_no_target(self) -> bool {
        self >= SteepVersion::Version2_1_0
    }

    pub fn looks_up_goto_in_every_file(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn answers_goto_without_symbol(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn answers_goto_with_uris(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn goes_to_singleton_method_from_module_function(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn validates_signatures_by_declaration(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn reports_signature_problem_once_per_location(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn reports_type_names_left_unresolved(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn supported_names() -> String {
        SteepVersion::ALL
            .iter()
            .map(|version| version.name())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl fmt::Display for SteepVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}
