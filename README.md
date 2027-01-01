# Strow
[![Crates.io Version](https://img.shields.io/crates/v/strow)](https://crates.io/crates/strow)
[![GitHub License](https://img.shields.io/github/license/cpollet/strow)](https://github.com/cpollet/strow/blob/master/LICENSE)
[![GitHub Actions WorkflowStatus](https://img.shields.io/github/actions/workflow/status/cpollet/strow/ci.yml)](https://github.com/cpollet/strow/actions/workflows/ci.yml)
[![Coveralls](https://img.shields.io/coverallsCoverage/github/cpollet/strow)](https://coveralls.io/github/cpollet/strow)


Strow is a symlink manger inspired by [GNU Stow](https://www.gnu.org/software/stow/) and [chezmoi](https://www.chezmoi.io/).

# Installation
```shell
$ cargo install --locked strow
```

# Usage
Source files are organized in packages that are "installed" to a target location. Installing a package creates symlinks
from the target directory to the source files. A typical use is to set the target to `$HOME`. Packages structure
(directory hierarchy) is respected while installing.

For instance, the following source directory structure defines the `strow` package:
```text
source
  strow
    .config
      strow
        config.yml
```
installing the `strow` package leads to the following symlinks when installed in `$HOME`:
```text
$HOME
  .config
    strow
      config -> /path/to/source/strow/.config/strow/config.yml
```

As opposed to other dotfile managers such as [chezmoi](https://www.chezmoi.io/), [yadm](https://yadm.io/) that provide
templating, encryption, machine-specific files, or git integration, the aim is to keep strow as simple and as
feature-less as possible, while providing means of implementing such features. This is accomplished through the means
of hooks.

On top of the basic symlink, hardlink or copies management that is similar to what 
[stow](https://www.gnu.org/software/stow/) or [chezmoi](https://www.chezmoi.io/) provide, strow can execute hooks that
are simple executable files (shell scripts, Python scripts, binaries, etc.), see below.

### Available commands
 * `list` list packages
 * `install` install packages (create symlinks, hardlinks or copies files), executing `pre_install` and `post_install`
   hooks if the executables exist
 * `uninstall` the reverse of `install`, executing `pre_uninstall` and `post_uninstall`; is it worth noting that if
   the file present in the target is not identical to the same as the one in the source, it is not deleted from the
   target
 * `reinstall` an `uninstall` followed by an `install`
 * `collect` moves files into a package and create symlinks in place
 * `check` checks and optionally cleans invalid symlinks

Refer to the help of each comment (`strow [command] -h`) for more details.

### config.yml
Several options can be configured through a configuration file, `config.yml`. This file is
searched in any of the following location (the first one found is used):
 1. the value passed with the `-c` argument
 2. `${XDG_CONFIG_HOME}/strow/config.yml`
 3. `${HOME}/.config/strow/config.yml`
 4. `${HOME}/.strow.yml`

The general structure is as follows:
```yml
env:
  source: playground/dotfiles # same as `-s playground/dotfiles` cli argument
  home: playground/home           # same as `-t playground/home` cli argument
  # environment variables, see 'Hooks' section
  name: value                     # same as -e name=value` cli argument
ignores:
  # see 'ignores' section
  - .*\.tmpl
# see 'mode' section
mode: symlink
mode_overrides:
  - mode: copy
    regex: /\.password
```

Additionally, configuration can be extended at the package level. This is done by creating a `config.yml` file in the
`strow.d` directory at the root of packages.

The root config and the package config are merges as such:
 - `env.strow_source` and `env.source` are taken from the root config; setting them in the package config is an error;
 - `env.*` are appended to the root config, identical keys overrides the root config ones;
 - `ignores` elements are appended
 - `mode` overrides the root config `mode`

### ignores
Every element of the `ignores` list is used as a
[regular expression](https://docs.rs/regex/latest/regex/#syntax) that is matched against source file. If the source
file matches any of the expressions, the symlink is not created.

If the expression starts with either `^` or `/`, it is anchored to the package's root. This means that the file
`package/file.txt` will be matched against `/file\.txt` but the file `package/dir/file.txt` will not.

An expression that ends with `/` will only match directories.

### mode
One of `symlink` (default), `copy`, and `hardlink`.

### mode_overrides
In addition to the global or package-global mode specified with the `mode` configuration option, one can specify
individual pattern to have their own dedicated mode. In the configuration example above, all files are installed as
symlinks, but the `.password` located at the package root is copied rather than symlinked. 

### Meta-packages
Meta-packages exist in order to be able to group several packages together to install,
uninstall, etc. them together. For instance, one could group into a `terminal` meta-package
the following packages: `tmux`, `zsh`, and `nvim`. When installing `terminal`, stow actually installs `tmux`, `zsh`,
and `nvim` as if they were all installed individually.

There are no hooks at the meta package level, but hooks on the grouped packages are executed as expected.

Meta-package can be created in two ways:
1. a package file in place of a package folder. Each non-empty line of that file is considered being a package member
    of the meta-package;
2. an empty package directory that only contains `package/strow.d/pre_install` and `package/strow.d/pre_install`
   hook scripts. These scripts execute `strow install ...` or `strow uninstall ...`.

### Hooks
The hooks reside in a `strow.d/` directory at the root of each package. When executed, the
hook has the package's root directory as the current directory. Several environment variables are set automatically,
see environment section below.

If present and executable, the following files are executed as part of the `install` and
`uninstall` commands:

 * `package/strow.d/pre_install`: executed before any installation modification is
   executed. if the execution fails or if the execution returns a non-zero exit code,
   the installation of the package is canceled, and strow does not perform any
   modification on the filesystem. Note that the modification potentially performed by the
   hook itself are persistent.
 * `package/strow.d/post_install`: executed after all installation modifications are
   performed. A failure or a non-zero exit code does not revert the installation of the
   package
 * `package/strow.d/pre_uninstall`: executed before any uninstallation modification is
   executed. if the execution fails or if the execution returns a non-zero exit code,
   the uninstallation of the package is canceled, and strow does not perform any
   modification on the filesystem. Note that the modification potentially performed by the
   hook itself are persistent.
 * `package/strow.d/post_uninstall`: executed after all uninstallation modifications are
   performed. A failure or a non-zero exit code does not revert the installation of the
   package

When executed, the working directory fo the hook is set to the package root directory (`package/`), and the following
environment variables are set automatically:
 * `STROW_SOURCE` the source directory, i.e. where the symlinks will point to
 * `STROW_TARGET` the target directory, i.e. where the symlinks will be created
 * `STROW_HOSTNAME`
 * `STROW_PLATFORM`
 * `STROW_DISTRO`
 * `STROW_DESKTOP_ENV`
 * `STROW_ARCH`

Others can be defined in arguments, using the `-e name=value` repeatable argument or set in
`config.yml` as such:
```yml
env:
  name: value  # same as -e name=value` cli argument
```

All environment variables defined in the cli arguments or in the `config.yml` are converted
to upper-case and prefixed with `STROW_`. All pre-existing environment variables are passed
as is. 

#### Example hook: encryption
The following hooks can be used to implement automatic decryption. In
`package/strow.d/pre_install`:
```shell
#!/usr/bin/env bash
gpg --output .password --decrypt password.gpg
chmod 600 .password
```
will decrypt `package/password.gpg` and place the cleartext version in `package/.password`. The symlink will be created
for both files. In order to prevent the symlink to `password.gpg` to be created, one can add it to the package-local
ignore file (`package/strowignore.txt`, see specific section for details):
```text
/password.gpg
```
In addition to the pre-install hook, the following post-uninstall hook (`package/strow.d/post_uninstall`) can be used
to remove the cleartext file when not used anymore:
```shell
#!/usr/bin/env bash
rm .password
```

In order to also hide the file name, one can create a tar archive that contains the file to encrypt. Its name will be
encrypted as part of the archive content, and only the tar filename will be exposed in cleartext.

#### Example hook: templating
Hooks can also be used to implement templating or machine-specific files using environment
variables. An example using 
[envsubst](https://man7.org/linux/man-pages/man1/envsubst.1.html):
```shell
#!/usr/bin/env bash
cat template.conf.tmpl | envsubst > complate.conf
```
Other tools can be used. See for instance
[how to build configuration files from templates with bash](https://stackoverflow.com/questions/2914220/bash-templating-how-to-build-configuration-files-from-templates-with-bash).

In order to skip the symlink to `template.conf.tmpl` the following can be added to `package/strowignore.txt`:
```text
.*\.tmpl
```

#### Example hook: machine specific configuration file
One can have several versions of the same configuration file and select the desired one 
depending on specific machine attributes, such as:
```shell
#!/usr/bin/env bash
case "$HOSTNAME" in
  laptop)
    cp config#laptop config.conf
    ;;
  desktop)
    cp config#desktop config.conf
    ;;
esac
```
Again, in order to skip the symlink to `config#laptop` and `config#desktop` the following
can be added to `package/strowignore.txt`:
```text
.*#.*
```