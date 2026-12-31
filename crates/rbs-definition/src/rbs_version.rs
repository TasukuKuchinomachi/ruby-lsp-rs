use std::{fmt, fs, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RbsVersion {
    Version4_1,
    Version4_2,
    Version4_3,
    #[default]
    Version4_4,
}

impl RbsVersion {
    pub const ALL: [RbsVersion; 4] = [
        RbsVersion::Version4_1,
        RbsVersion::Version4_2,
        RbsVersion::Version4_3,
        RbsVersion::Version4_4,
    ];

    pub fn of_release(release: &str) -> Option<RbsVersion> {
        let segments = release_segments(release)?;
        RbsVersion::ALL
            .into_iter()
            .find(|version| segments.len() == 3 && segments[..2] == version.major_and_minor())
    }

    fn major_and_minor(self) -> [u64; 2] {
        match self {
            RbsVersion::Version4_1 => [4, 1],
            RbsVersion::Version4_2 => [4, 2],
            RbsVersion::Version4_3 => [4, 3],
            RbsVersion::Version4_4 => [4, 4],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            RbsVersion::Version4_1 => "4.1",
            RbsVersion::Version4_2 => "4.2",
            RbsVersion::Version4_3 => "4.3",
            RbsVersion::Version4_4 => "4.4",
        }
    }

    pub fn skips_aligning_same_type_parameter_names(self) -> bool {
        match self {
            RbsVersion::Version4_1 => false,
            RbsVersion::Version4_2 | RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn aligns_super_class_arguments(self) -> bool {
        match self {
            RbsVersion::Version4_1 => false,
            RbsVersion::Version4_2 | RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn aligns_module_self_types(self) -> bool {
        match self {
            RbsVersion::Version4_1 => false,
            RbsVersion::Version4_2 | RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn deduplicates_module_self_types_with_locations(self) -> bool {
        match self {
            RbsVersion::Version4_1 => false,
            RbsVersion::Version4_2 | RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn renames_bounds_from_old_type_parameter_names(self) -> bool {
        match self {
            RbsVersion::Version4_1 => false,
            RbsVersion::Version4_2 | RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn accepts_singleton_module_self_types(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 => false,
            RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn substitutes_types_of_composed_substitution(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 => false,
            RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn substitutes_instance_and_class_of_self_types(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 => false,
            RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn reports_unknown_type_names_as_written(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 => false,
            RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn resolves_absolute_names_without_context(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 => false,
            RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn ignores_wildcard_use_of_empty_namespace(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 => false,
            RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn locates_unknown_inline_alias_at_declaration(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 => false,
            RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn checks_recursion_through_singleton_super_classes(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 => false,
            RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn skips_variance_without_type_parameters(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 => false,
            RbsVersion::Version4_3 | RbsVersion::Version4_4 => true,
        }
    }

    pub fn rejects_unresolved_type_names(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 | RbsVersion::Version4_3 => false,
            RbsVersion::Version4_4 => true,
        }
    }

    pub fn substitutes_variables_as_type_parameter_bounds(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 | RbsVersion::Version4_3 => false,
            RbsVersion::Version4_4 => true,
        }
    }

    pub fn keeps_singleton_new_of_class(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 | RbsVersion::Version4_3 => false,
            RbsVersion::Version4_4 => true,
        }
    }

    pub fn allows_instance_variable_of_module_included_twice(self) -> bool {
        match self {
            RbsVersion::Version4_1 | RbsVersion::Version4_2 | RbsVersion::Version4_3 => false,
            RbsVersion::Version4_4 => true,
        }
    }

    pub fn supported_names() -> String {
        RbsVersion::ALL
            .iter()
            .map(|version| format!("{}.x", version.name()))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl fmt::Display for RbsVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

pub fn release_segments(release: &str) -> Option<Vec<u64>> {
    release
        .split('.')
        .map(|segment| segment.parse().ok())
        .collect()
}

pub fn release_of_gem_directory(directory: &Path) -> Option<String> {
    let version_file = fs::read_to_string(directory.join("lib/rbs/version.rb")).ok();
    let from_version_file = version_file.as_deref().and_then(|content| {
        content.lines().find_map(|line| {
            line.trim()
                .strip_prefix("VERSION = \"")?
                .strip_suffix('"')
                .map(str::to_string)
        })
    });
    from_version_file.or_else(|| {
        directory
            .file_name()?
            .to_str()?
            .strip_prefix("rbs-")
            .map(str::to_string)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_belongs_to_the_version_of_its_major_and_minor() {
        assert_eq!(
            RbsVersion::of_release("4.1.3"),
            Some(RbsVersion::Version4_1)
        );
        assert_eq!(
            RbsVersion::of_release("4.1.0"),
            Some(RbsVersion::Version4_1)
        );
        assert_eq!(
            RbsVersion::of_release("4.2.0"),
            Some(RbsVersion::Version4_2)
        );
        assert_eq!(
            RbsVersion::of_release("4.4.1"),
            Some(RbsVersion::Version4_4)
        );
        assert_eq!(RbsVersion::of_release("4.0.3"), None);
        assert_eq!(RbsVersion::of_release("4.5.0"), None);
        assert_eq!(RbsVersion::of_release("4.2.0.pre.1"), None);
        assert_eq!(RbsVersion::of_release("4.2"), None);
    }
}
