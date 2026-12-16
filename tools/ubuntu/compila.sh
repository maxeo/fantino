#!/bin/bash
# Copia i sorgenti da Windows nella home di Ubuntu, esegue i test e compila.
# Compilare direttamente su /mnt/d sarebbe molto più lento.
set -eo pipefail
export PATH="$HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin"
ORIGINE="$(cd "$(dirname "$0")/../.." && pwd)"
mkdir -p ~/fantino
rm -rf ~/fantino/crates ~/fantino/dist
tar -C "$ORIGINE" --exclude=./target --exclude=./node_modules -cf - . | tar -xf - -C ~/fantino
cd ~/fantino
cargo test --release -p fantino-core 2>&1 | grep -E '^(test |error)|panicked|left:|right:|-->'
cargo build --release 2>&1 | grep -E '^(error|warning)|Finished|-->' -A8
ls -la target/release/fantino
