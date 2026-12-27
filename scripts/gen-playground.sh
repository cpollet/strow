#!/usr/bin/env bash

rm -rf playground

mkdir -p playground/dotfiles/dircolors/.config
echo 'dircolor' > playground/dotfiles/dircolors/.config/dircolors

mkdir -p playground/dotfiles/nvim/.config/nvim/lua
echo 'main.lua'> playground/dotfiles/nvim/.config/nvim/lua/main.lua

mkdir -p playground/dotfiles/strow/.config/strow
echo "
env:
  strow_home: playground/dotfiles
  home: playground/home
  cfg_custom: \"from config file\"
ignores:
  - .*\.tmpl
" > playground/dotfiles/strow/.config/strow/config.yml

mkdir -p playground/dotfiles/cli/strow.d
echo -e "#!/usr/bin/env bash
strow install nvim term
" > playground/dotfiles/cli/strow.d/post_install

echo -e "#!/usr/bin/env bash
strow uninstall nvim term
" > playground/dotfiles/cli/strow.d/post_uninstall

mkdir -p playground/dotfiles/tmux/.config/tmux
echo 'tmux.conf' > playground/dotfiles/tmux/.config/tmux/tmux.conf

mkdir -p playground/dotfiles/tmux/strow.d
echo "
HOME               | \$HOME
USER               | \$USER
STROW_HOME         | \$STROW_HOME
STROW_TARGET       | \$STROW_TARGET
STROW_HOSTNAME     | \$STROW_HOSTNAME
STROW_PLATFORM     | \$STROW_PLATFORM
STROW_DISTRO       | \$STROW_DISTRO
STROW_DESKTOP_ENV  | \$STROW_DESKTOP_ENV
STROW_ARCH         | \$STROW_ARCH
STROW_CFG_CUSTOM   | \$STROW_CFG_CUSTOM
STROW_CLI_CUSTOM   | \$STROW_CLI_CUSTOM
" > playground/dotfiles/tmux/tmux-home.conf.tmpl

echo "#!/usr/bin/env bash
cat tmux-home.conf.tmpl | envsubst > .config/tmux/tmux-home.conf
" > playground/dotfiles/tmux/strow.d/pre_install

mkdir -p playground/dotfiles/zsh
echo '.zshrc' > playground/dotfiles/zsh/.zshrc

mkdir -p playground/dotfiles/zsh/strow.d

echo -e "#!/usr/bin/env bash
rm -f .password 2>/dev/null
" > playground/dotfiles/zsh/strow.d/post_uninstall

mkdir -p playground/dotfiles/password/strow.d

echo -n 'my-secret-password' > playground/dotfiles/password/.password

gpg \
  --passphrase p \
  --pinentry-mode loopback \
  --batch \
  --cipher-algo AES256 \
  --output playground/dotfiles/password/password.gpg \
  --symmetric playground/dotfiles/password/.password

rm playground/dotfiles/password/.password

echo "#!/usr/bin/env bash
#echo \"from: \$(pwd) to \$1\"
echo \"password is 'p'\"
echo \"hit enter to continue to decrypt\"
read
gpg --output .password --decrypt password.gpg
chmod 600 .password
" > playground/dotfiles/password/strow.d/pre_install

echo -e "ignores:
  - /password.gpg
mode_overrides:
  - mode: copy
    regex: \.password
" > playground/dotfiles/password/strow.d/config.yml


echo "
tmux
zsh
password
term1
" > playground/dotfiles/term

echo "
dircolors
" > playground/dotfiles/term1

mkdir -p playground/home/.config/htop
echo 'htoprc' > playground/home/.config/htop/htoprc

mkdir -p playground/home/.config/tmux
echo 'tmux.conf' > playground/home/.config/tmux/tmux.conf

chmod +x playground/dotfiles/*/strow.d/{pre,post}_{un,}install 2>/dev/null
ln -s $(pwd)/playground/dotfiles/dircolors/dircolors playground/home/dircolors