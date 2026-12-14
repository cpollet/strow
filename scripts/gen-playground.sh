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

echo "
tmux
zsh
" > playground/dotfiles/term

mkdir -p playground/dotfiles/tmux/.config/tmux
echo 'tmux.conf' > playground/dotfiles/tmux/.config/tmux/tmux.conf

mkdir -p playground/dotfiles/zsh
echo '.zshrc' > playground/dotfiles/zsh/.zshrc

mkdir -p playground/home/.config/htop
echo 'htoprc' > playground/home/.config/htop/htoprc

mkdir -p playground/home/.config/tmux
echo 'tmux.conf' > playground/home/.config/tmux/tmux.conf

ln -s $(pwd)/playground/dotfiles/dircolors/dircolors playground/home/dircolors