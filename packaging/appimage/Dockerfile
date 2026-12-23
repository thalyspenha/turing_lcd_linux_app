# Ambiente de compilação do AppImage. A base antiga define a glibc mínima
# exigida do sistema de quem roda o arquivo (Ubuntu 22.04: glibc 2.35).
FROM ubuntu:22.04

ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential ca-certificates curl file pkg-config libcairo2-dev \
        libfontconfig1 fonts-dejavu-core \
    && rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/opt/rustup PATH=/opt/cargo/bin:/opt/tools:$PATH
RUN curl -sSf https://sh.rustup.rs \
        | CARGO_HOME=/opt/cargo sh -s -- -y --profile minimal --default-toolchain stable --no-modify-path \
    && chmod -R a+rX /opt/rustup /opt/cargo

# Sem FUSE no contêiner: as ferramentas se extraem a cada execução.
ENV APPIMAGE_EXTRACT_AND_RUN=1
RUN mkdir -p /opt/tools && cd /opt/tools \
    && curl -sSfLO https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage \
    && curl -sSfLO https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/continuous/linuxdeploy-plugin-appimage-x86_64.AppImage \
    && chmod 755 *.AppImage \
    && sha256sum *.AppImage > ferramentas.sha256
