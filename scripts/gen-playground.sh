#!/usr/bin/env bash

rm -rf playground/dotfiles
rm -rf playground/home

mkdir -p playground/dotfiles/dircolors/.config
echo 'dircolor' > playground/dotfiles/dircolors/.config/dircolors

mkdir -p playground/dotfiles/nvim/.config/nvim/lua
echo 'main.lua'> playground/dotfiles/nvim/.config/nvim/lua/main.lua

mkdir -p playground/dotfiles/strow/.config/strow
echo "
env:
  strow_home: playground/dotfiles
  home: playground/home
metapackages:
  - name: cli
    packages:
      - nvim
      - dircolors
      - tmux
      - zsh
" > playground/dotfiles/strow/.config/strow/config.yml

mkdir -p playground/dotfiles/tmux/.config/tmux
echo 'tmux.conf' > playground/dotfiles/tmux/.config/tmux/tmux.conf

mkdir -p playground/dotfiles/zsh
echo '.zshrc' > playground/dotfiles/zsh/.zshrc
echo -n 'my-secret-password' > playground/dotfiles/zsh/.password
mkdir -p playground/dotfiles/zsh/strow.d
gpg \
  --passphrase password \
  --pinentry-mode loopback \
  --batch \
  --cipher-algo AES256 \
  --output playground/dotfiles/zsh/strow.d/.password.gpg \
  --symmetric playground/dotfiles/zsh/.password
rm playground/dotfiles/zsh/.password
echo "#!/usr/bin/env bash
echo \"from: \$(pwd) to \$1\"
echo \"password is 'password'\"
echo \"hit enter to continue to decrypt\"
read
gpg --output .password --decrypt strow.d/.password.gpg
chmod 600 .password
" > playground/dotfiles/zsh/strow.d/pre-install
echo -e "#!/usr/bin/env bash\necho \"from: \$(pwd) to \$1\"" > playground/dotfiles/zsh/strow.d/post-install
echo -e "#!/usr/bin/env bash\necho \"from: \$(pwd) to \$1\"" > playground/dotfiles/zsh/strow.d/pre-uninstall
echo -e "#!/usr/bin/env bash
echo \"from: \$(pwd) to \$1\"
rm -f .password
" > playground/dotfiles/zsh/strow.d/post-uninstall
chmod +x playground/dotfiles/zsh/strow.d/*

echo "
tmux
zsh
" > playground/dotfiles/term

mkdir -p playground/home/.config/htop
echo 'htoprc' > playground/home/.config/htop/htoprc

mkdir -p playground/home/.config/tmux
echo 'tmux.conf' > playground/home/.config/tmux/tmux.conf

ln -s $(pwd)/playground/dotfiles/dircolors/dircolors playground/home/dircolors