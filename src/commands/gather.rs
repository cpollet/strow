use crate::Env;
use crate::cli::{Gather, Install};
use crate::commands::Command;
use crate::config::Config;
use crate::domain::ResolveDir;
use anyhow::Context;

impl Command for Gather {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        let source = self.source.as_ref().resolve_dir(env)?;
        let target = self.target.as_ref().resolve_dir(env)?;

        let package_dir = self.package.ensure_dir(&source, env.fs)?;

        for file in &self.files {
            let from = target.join(file);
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

            if can_move {
                env.fs
                    .rename(&from, &to)
                    .with_context(|| format!("Could not rename {}", from.display()))?;
            }
        }

        Install {
            source: self.source,
            target: self.target,
            packages: vec![self.package],
        }
        .execute(env, config)
    }
}

impl Gather {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::{Tree, create_dirs, create_file};
    use crate::domain::{Package, Source, Target};
    use crate::env::EnvBuilder;
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use insta::assert_snapshot;

    #[test]
    fn test_gather_moves_file() {
        let root = create_dirs();

        create_file(&root.target, "package.conf", "package.conf content").unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Gather {
            source: Some(source),
            target: Some(target),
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
    fn test_gather_moves_nested_file() {
        let root = create_dirs();

        create_file(&root.target, "p/package.conf", "package.conf content").unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Gather {
            source: Some(source),
            target: Some(target),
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
    fn test_gather_skips_existing_file() {
        let root = create_dirs();

        create_file(&root.target, "package.conf", "package.conf content").unwrap();
        create_file(&root.source, "package/package.conf", "existing").unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Gather {
            source: Some(source),
            target: Some(target),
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
    fn test_gather_skips_existing_folder() {
        let root = create_dirs();

        create_file(&root.target, "p/package.conf", "package.conf content").unwrap();
        create_file(&root.source, "package/p/package.conf", "existing").unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Gather {
            source: Some(source),
            target: Some(target),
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
    fn test_gather_moves_file_in_existing_folder() {
        let root = create_dirs();

        create_file(&root.target, "p/package1.conf", "package1.conf content").unwrap();
        create_file(&root.target, "p/package2.conf", "package2.conf content").unwrap();
        create_file(&root.source, "package/p/package1.conf", "existing").unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        Gather {
            source: Some(source),
            target: Some(target),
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
