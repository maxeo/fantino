#!/usr/bin/env bash
# Misura della navigazione sul campione pubblico (REQ-581 - REQ-586): scarica eShop e MudBlazor ai commit fissati qui
# sotto in una cartella temporanea (mai nel repository), estrae con Roslyn le risposte giuste e confronta Fantino.
# Uso: tools/prove/navigazione/campione.sh [cartella di lavoro]
# Serve: git, .NET SDK 10 o successivo, Rust. I rapporti finiscono in tools/prove/navigazione/rapporti.
# Il progetto finto si prova da solo con: prova-navigazione finto
set -euo pipefail

ESHOP=f75cb1d7f56b6a65dbe0eb578a3e8317a542d6bd
MUDBLAZOR=f1baffc8ae971cd2990cdba34c14b07abda83dbd

QUI="$(cd "$(dirname "$0")" && pwd)"
LAVORO="${1:-${TMPDIR:-/tmp}/fantino-campione}"
mkdir -p "$LAVORO" "$QUI/rapporti"

scarica() { # nome url commit
  if [ ! -d "$LAVORO/$1/.git" ]; then
    git clone --quiet --filter=blob:none "$2" "$LAVORO/$1"
  fi
  git -C "$LAVORO/$1" checkout --quiet "$3"
}
scarica eShop https://github.com/dotnet/eShop.git "$ESHOP"
scarica MudBlazor https://github.com/MudBlazor/MudBlazor.git "$MUDBLAZOR"

# Solo nuget.org: i feed privati della macchina non servono e possono chiedere credenziali.
cat > "$LAVORO/nuget.config" <<'EOF'
<?xml version="1.0" encoding="utf-8"?>
<configuration>
  <packageSources>
    <clear />
    <add key="nuget.org" value="https://api.nuget.org/v3/index.json" />
  </packageSources>
</configuration>
EOF

dotnet build -c Release "$QUI/roslyn/Roslyn.csproj" -nologo -v q
( cd "$QUI/motore" && cargo build --release -q )
STRUMENTO="$QUI/motore/target/release/prova-navigazione"
[ -x "$STRUMENTO" ] || STRUMENTO="$STRUMENTO.exe"
ROSLYN="$QUI/roslyn/bin/Release/net10.0/Roslyn.dll"

misura() { # nome soluzione sigla
  ( cd "$LAVORO" && dotnet restore "$LAVORO/$1/$2" --configfile "$LAVORO/nuget.config" -v q )
  dotnet "$ROSLYN" "$LAVORO/$1/$2" "$LAVORO/$1" "$LAVORO/casi-$3.json" 500 100 5 "$LAVORO/altri-$3.json"
  "$STRUMENTO" casi "$LAVORO/$1" "$LAVORO/casi-$3.json" "$QUI/rapporti/dichiarazioni-$3.md"
  "$STRUMENTO" altri "$LAVORO/$1" "$LAVORO/altri-$3.json" "$QUI/rapporti/utilizzi-gerarchia-$3.md"
}
# eShop senza le app MAUI, che chiedono workload in più.
misura eShop eShop.Web.slnf eshop
misura MudBlazor src/MudBlazor.slnx mud
