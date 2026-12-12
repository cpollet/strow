use crate::Env;
use crate::cli::List;
use crate::commands::Command;
use crate::domain::ResolveDir;

impl Command for List {
    fn execute(self, env: &mut Env) -> anyhow::Result<()> {
        let source = self.source.as_ref().resolve_dir(env)?;

        for entry in env.fs.read_dir(&source)? {
            if env.fs.is_dir(entry.path()) {
                println!(
                    "{}",
                    entry
                        .path()
                        .file_name()
                        .expect("the path is a directory")
                        .display()
                );
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EnvBuilder;
    use crate::commands::tests::{create_dirs, create_file};
    use crate::domain::Source;
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use insta::assert_snapshot;

    #[test]
    fn test_success() {
        let root = create_dirs();
        create_file(&root.source, "package/file.conf", "file content").unwrap();
        // let tmpdir = tempdir().unwrap();
        // let pkgdir = tmpdir.path().join("package");
        // fs::create_dir(pkgdir).unwrap();
        let source = Source::from(&root.source);

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = EnvBuilder::new(&mut fs).build();
        List {
            source: Some(source),
        }
        .execute(&mut env)
        .unwrap();

        // todo test me
        assert_snapshot!(format!(
            "{:#?}",
            fs.records(root.source.canonicalize().unwrap()),
        ));
        //assert_eq!(str::from_utf8(&env.stdout).unwrap(), "package\n");
    }
}
