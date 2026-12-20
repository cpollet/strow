#!/usr/bin/env bash

scripts/gen-playground.sh
cargo run -- -v -s playground/dotfiles -t playground/home reinstall strow
