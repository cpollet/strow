use crate::Env;
use crate::cli::{Gather, Install};
use crate::commands::Command;
use crate::domain::ResolveDir;
use anyhow::Context;
use std::fs;
use std::io::Write;

impl Command for Gather {
    fn execute<O, E>(self, env: &mut Env<O, E>) -> anyhow::Result<()>
    where
        O: Write,
        E: Write,
    {
        let source = self.source.as_ref().resolve_dir(env)?;
        let target = self.target.as_ref().resolve_dir(env)?;

        let package_dir = self.package.ensure_dir(&source)?;

        for file in &self.files {
            let from = target.join(file);
            let to = package_dir.join(file);

            let mut can_move = true;
            if !from.exists() {
                writeln!(env.stderr, "{} does not exist", from.display())?;
                can_move = false;
            }

            if to.exists() {
                writeln!(env.stderr, "{} already exists", to.display())?;
                can_move = false;
            }

            if can_move {
                fs::rename(&from, &to)
                    .with_context(|| format!("Could not rename {}", from.display()))?;
                writeln!(env.stderr, "{} moved to {}", from.display(), to.display())?;
            }
        }

        Install {
            source: self.source,
            target: self.target,
            packages: vec![self.package],
        }
        .execute(env)
    }
}

impl Gather {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::{Tree, create_dirs, create_file};
    use crate::domain::{Package, Source, Target};
    use insta::assert_snapshot;

    #[test]
    fn test_gather_moves_file() {
        let root = create_dirs();

        create_file(&root.target, "package.conf", "package.conf content").unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut env = Env::empty();

        Gather {
            source: Some(source),
            target: Some(target),
            package: Package::from("package"),
            files: vec!["package.conf".into()],
        }
        .execute(&mut env)
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{}\n{}\n{after}",
            env.stdout_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            env.stderr_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
        ));
    }

    #[test]
    fn test_gather_moves_nested_file() {
        let root = create_dirs();

        create_file(&root.target, "p/package.conf", "package.conf content").unwrap();
        let before = Tree::new(root.root.path()).walk(root.root.path());

        let source = Source::from(&root.source);
        let target = Target::from(&root.target);

        let mut env = Env::empty();
        Gather {
            source: Some(source),
            target: Some(target),
            package: Package::from("package"),
            files: vec!["p".into()],
        }
        .execute(&mut env)
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{}\n{}\n{after}",
            env.stdout_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            env.stderr_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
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

        let mut env = Env::empty();
        Gather {
            source: Some(source),
            target: Some(target),
            package: Package::from("package"),
            files: vec!["package.conf".into()],
        }
        .execute(&mut env)
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{}\n{}\n{after}",
            env.stdout_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            env.stderr_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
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

        let mut env = Env::empty();
        Gather {
            source: Some(source),
            target: Some(target),
            package: Package::from("package"),
            files: vec!["p".into()],
        }
        .execute(&mut env)
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{}\n{}\n{after}",
            env.stdout_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            env.stderr_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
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

        let mut env = Env::empty();
        Gather {
            source: Some(source),
            target: Some(target),
            package: Package::from("package"),
            files: vec!["p/package2.conf".into()],
        }
        .execute(&mut env)
        .unwrap();

        let after = Tree::new(root.root.path()).walk(root.root.path());
        assert_snapshot!(format!(
            "{before}\n{}\n{}\n{after}",
            env.stdout_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
            env.stderr_as_str().replace(
                root.root.path().canonicalize().unwrap().to_str().unwrap(),
                ""
            ),
        ));
    }
}
