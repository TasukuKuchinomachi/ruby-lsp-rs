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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryFileExclusion {
    Nowhere,
    FromEveryTarget,
    FromTargetOfLibrary,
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

    pub fn skips_inline_sources_in_ruby_definitions(self) -> bool {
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

    pub fn validates_signatures_by_declaration(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn reports_signature_problem_once_per_location(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn reports_type_names_left_unresolved(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn converts_tuples_with_to_ary(self) -> bool {
        self >= SteepVersion::Version2_1_0
    }

    pub fn converts_array_hints_with_to_ary(self) -> bool {
        self >= SteepVersion::Version2_1_0
    }

    pub fn parses_ruby_3_4(self) -> bool {
        self >= SteepVersion::Version2_1_0
    }

    pub fn locates_missing_methods_of_numbered_blocks(self) -> bool {
        self >= SteepVersion::Version2_1_0
    }

    pub fn expands_aliases_of_block_parameters(self) -> bool {
        self >= SteepVersion::Version2_1_0
    }

    pub fn hints_block_arguments_with_procs(self) -> bool {
        self >= SteepVersion::Version2_1_0
    }

    pub fn compares_literals_by_subtyping(self) -> bool {
        self >= SteepVersion::Version2_1_0
    }

    pub fn shares_shapes_between_contexts(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn shares_subtyping_results_between_contexts(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn caches_subtyping_success_without_trace(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn finds_literals_in_unions_by_equality(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn reports_deprecated_names_of_inline_aliases(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn treats_undefined_type_names_as_untyped(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn indexes_every_member_declared_in_ruby(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn jumps_from_for_loops_with_break(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn includes_jump_values_in_types(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn refines_pure_calls_of_case_values(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn prefers_narrower_return_types_of_pure_calls(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn solves_hints_after_block_bodies(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn narrows_record_unions_by_keys(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn accepts_any_self_type_of_methods(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn derives_instance_and_class_from_self_type(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn types_singleton_class_bodies_by_receiver(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn relates_signature_problems_to_other_locations(self) -> bool {
        self >= SteepVersion::Version2_2_0
    }

    pub fn library_file_exclusion(self) -> LibraryFileExclusion {
        match self {
            SteepVersion::Version2_0_0 | SteepVersion::Version2_1_0 => {
                LibraryFileExclusion::Nowhere
            }
            SteepVersion::Version2_2_0 => LibraryFileExclusion::FromEveryTarget,
            SteepVersion::Version2_2_1 => LibraryFileExclusion::FromTargetOfLibrary,
        }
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
