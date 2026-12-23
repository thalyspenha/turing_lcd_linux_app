#!/bin/sh
# Roda dentro do contêiner, com o projeto montado em /src.
set -eu
out=/src/target/appimage
export CARGO_HOME=$out/cargo-home CARGO_TARGET_DIR=$out/build
cd /src
cargo build --release --locked
cargo build --release --locked --manifest-path gui/Cargo.toml

appdir=$out/AppDir
rm -rf "$appdir"
mkdir -p "$appdir/usr/share/applications"
cp packaging/turing.desktop "$appdir/usr/share/applications/turing.desktop"

cd "$out"
rm -f Turing-*.AppImage
# turing-gui primeiro: o AppRun abre a janela. A CLI fica ao lado, como em target/release.
LDAI_OUTPUT=Turing-x86_64.AppImage linuxdeploy-x86_64.AppImage \
    --appdir "$appdir" \
    --executable "$CARGO_TARGET_DIR/release/turing-gui" \
    --executable "$CARGO_TARGET_DIR/release/turing" \
    --desktop-file "$appdir/usr/share/applications/turing.desktop" \
    --icon-file /src/packaging/turing.svg \
    --output appimage
cp /opt/tools/ferramentas.sha256 "$out/"
ls -l "$out/Turing-x86_64.AppImage"
