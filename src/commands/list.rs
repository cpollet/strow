use crate::Env;
use crate::cli::List;
use crate::domain::ResolveDir;
use std::{fs, io};

impl List {
    pub fn execute<O, E>(&self, env: &mut Env<O, E>) -> anyhow::Result<()>
    where
        O: io::Write,
        E: io::Write,
    {
        let source = self.source.as_ref().resolve_dir(env)?;

        for entry in fs::read_dir(&source)? {
            match entry {
                Ok(entry) => {
                    if entry.file_type()?.is_dir() {
                        writeln!(
                            env.stdout,
                            "{}",
                            entry
                                .path()
                                .file_name()
                                .expect("the path is a directory")
                                .display()
                        )?;
                    }
                }
                Err(e) => {
                    writeln!(env.stderr, "Error while reading directory: {e}")?;
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::Env;
    use crate::cli::List;
    use crate::domain::Source;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_success() {
        let tmpdir = tempdir().unwrap();
        let pkgdir = tmpdir.path().join("package");
        fs::create_dir(pkgdir).unwrap();
        let source = Source::from(tmpdir.path().to_str().unwrap());

        let mut env = Env::empty();
        List {
            source: Some(source),
        }
        .execute(&mut env)
        .unwrap();

        assert_eq!(str::from_utf8(&env.stdout).unwrap(), "package\n");
    }
}
