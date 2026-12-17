#!/usr/bin/env bash
# Misura della navigazione sul campione pubblico (REQ-581 - REQ-586): scarica eShop e MudBlazor ai commit fissati qui
# sotto in una cartella temporanea (mai nel repository), estrae con Roslyn le risposte giuste e confronta Fantino.
# Uso: tools/e2e/navigation/sample.sh [cartella di lavoro]
# Serve: git, .NET SDK 10 o successivo, Rust. I rapporti finiscono in tools/e2e/navigation/reports.
# Il progetto finto si prova da solo con: navigation-check fixture
set -euo pipefail

ESHOP=f75cb1d7f56b6a65dbe0eb578a3e8317a542d6bd
MUDBLAZOR=f1baffc8ae971cd2990cdba34c14b07abda83dbd

HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="${1:-${TMPDIR:-/tmp}/fantino-sample}"
mkdir -p "$WORK" "$HERE/reports"

download() { # nome url commit
  if [ ! -d "$WORK/$1/.git" ]; then
    git clone --quiet --filter=blob:none "$2" "$WORK/$1"
  fi
  git -C "$WORK/$1" checkout --quiet "$3"
}
download eShop https://github.com/dotnet/eShop.git "$ESHOP"
download MudBlazor https://github.com/MudBlazor/MudBlazor.git "$MUDBLAZOR"

# Solo nuget.org: i feed privati della macchina non servono e possono chiedere credenziali.
cat > "$WORK/nuget.config" <<'EOF'
<?xml version="1.0" encoding="utf-8"?>
<configuration>
  <packageSources>
    <clear />
    <add key="nuget.org" value="https://api.nuget.org/v3/index.json" />
  </packageSources>
</configuration>
EOF

dotnet build -c Release "$HERE/roslyn/Roslyn.csproj" -nologo -v q
( cd "$HERE/engine" && cargo build --release -q )
TOOL="$HERE/engine/target/release/navigation-check"
[ -x "$TOOL" ] || TOOL="$TOOL.exe"
ROSLYN="$HERE/roslyn/bin/Release/net10.0/Roslyn.dll"

measure() { # nome soluzione sigla
  ( cd "$WORK" && dotnet restore "$WORK/$1/$2" --configfile "$WORK/nuget.config" -v q )
  dotnet "$ROSLYN" "$WORK/$1/$2" "$WORK/$1" "$WORK/cases-$3.json" 500 100 5 "$WORK/others-$3.json"
  "$TOOL" cases "$WORK/$1" "$WORK/cases-$3.json" "$HERE/reports/declarations-$3.md"
  "$TOOL" others "$WORK/$1" "$WORK/others-$3.json" "$HERE/reports/usages-hierarchy-$3.md"
}
# eShop senza le app MAUI, che chiedono workload in più.
measure eShop eShop.Web.slnf eshop
measure MudBlazor src/MudBlazor.slnx mud
