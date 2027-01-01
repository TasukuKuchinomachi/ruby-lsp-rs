use std::{fs, path::Path, process::Command};

#[test]
fn prints_the_diagnostics_of_a_file_checked_only_as_inline() {
    let project = std::env::temp_dir().join(format!("steep-inline-only-{}", std::process::id()));
    fs::create_dir_all(&project).expect("the project is created");
    fs::write(
        project.join("Steepfile"),
        "target :app do\n  check \"a.rb\", inline: true\nend\n",
    )
    .expect("the Steepfile is written");
    fs::write(project.join("a.rb"), "1.no_such_method\n").expect("the file is written");
    let check = |arguments: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_ruby-type-check"))
            .args(["check", "--steep-version=2.1.0", "--rbs-version=4.2.0"])
            .args(arguments)
            .current_dir(&project)
            .env(
                "RBS_GEM_DIRECTORY",
                Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/services/rbs_gem"),
            )
            .output()
            .expect("the command runs");
        String::from_utf8_lossy(&output.stdout).into_owned()
    };

    let printed = check(&[]);
    check(&["--save-expectations=expectations.yml"]);
    let saved = fs::read_to_string(project.join("expectations.yml")).expect("the file is saved");
    fs::remove_dir_all(&project).expect("the project is removed");

    assert!(printed.contains("Ruby::NoMethod"), "{printed}");
    assert_eq!(saved, "--- []\n");
}
