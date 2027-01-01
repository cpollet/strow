use crate::Env;
use crate::cli::{Collect, Install};
use crate::commands::Command;
use crate::config::{Config, Mode};
use crate::domain::File;

impl Command for Collect {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        let package_dir = self.package.ensure_dir(&env.strow_home, env.fs)?;

        for file in &self.files {
            let from = env.home.join(file);
            let to = package_dir.join(file);

            let mut can_move = true;
            if !env.fs.exists(&from) {
                eprintln!("{} does not exist", from.display());
                can_move = false;
            }

            if env.fs.exists(&to) {
                eprintln!("{} already exists", to.display());
                can_move = false;
            }

            let file = File {
                source: from,
                target: to,
                mode: Mode::default(),
            };
            let file = if config.dotfiles.unwrap_or_default() {
                file.replace_dot(&package_dir)
            } else {
                file
            };

            if can_move && let Err(e) = env.fs.rename(&file.source, &file.target) {
                eprintln!("Could not rename {}: {}", file.source.display(), e);
            }
        }

        Install {
            packages: vec![self.package],
        }
        .execute(env, config)
    }
}

impl Collect {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigBuilder;
    use crate::domain::Package;
    use crate::env;
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use crate::tests_helpers::{Dirs, Tree};
    use insta::assert_snapshot;

    #[test]
    fn test_collect_moves_file() {
        let root = Dirs::new();

        root.create_target_file("package.conf", "package.conf content")
            .unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Collect {
            package: Package::from("package"),
            files: vec!["package.conf".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }

    #[test]
    fn test_collect_moves_file_and_adds_dot_prefix() {
        let root = Dirs::new();

        root.create_target_file(".package.conf", "package.conf content")
            .unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Collect {
            package: Package::from("package"),
            files: vec![".package.conf".into()],
        }
        .execute(&mut env, &ConfigBuilder::default().with_dotfiles().build())
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }

    #[test]
    fn test_collect_moves_nested_file() {
        let root = Dirs::new();

        root.create_target_file("p/package.conf", "package.conf content")
            .unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Collect {
            package: Package::from("package"),
            files: vec!["p".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }

    #[test]
    fn test_collect_skips_existing_file() {
        let root = Dirs::new();

        root.create_target_file("package.conf", "package.conf content")
            .unwrap();
        root.create_source_file("package/package.conf", "existing")
            .unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Collect {
            package: Package::from("package"),
            files: vec!["package.conf".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }

    #[test]
    fn test_collect_skips_existing_folder() {
        let root = Dirs::new();

        root.create_target_file("p/package.conf", "package.conf content")
            .unwrap();
        root.create_source_file("package/p/package.conf", "existing")
            .unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Collect {
            package: Package::from("package"),
            files: vec!["p".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }

    #[test]
    fn test_collect_moves_file_in_existing_folder() {
        let root = Dirs::new();

        root.create_target_file("p/package1.conf", "package1.conf content")
            .unwrap();
        root.create_target_file("p/package2.conf", "package2.conf content")
            .unwrap();
        root.create_source_file("package/p/package1.conf", "existing")
            .unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Collect {
            package: Package::from("package"),
            files: vec!["p/package2.conf".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{after}\n{:#?}",
            fs.records(root.root.path().canonicalize().unwrap()),
        ));
    }
}
