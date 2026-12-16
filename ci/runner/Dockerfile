# Self-hosted GitHub Actions runner for Nuralink (server 152.118.116.155, user feb).
#
# The runner runs CI steps directly inside this container (no Docker socket is mounted, which
# keeps untrusted pull-request code away from the host Docker daemon). It includes Rust 1.100.1
# (edition 2024) with clippy/rustfmt and Node.js 24. Database tests reach the dedicated
# PostgreSQL container `nuralink-ci-postgres` on 127.0.0.1:55433 through host networking.
FROM ghcr.io/actions/actions-runner:latest

USER root

ENV DEBIAN_FRONTEND=noninteractive \
    RUSTUP_HOME=/opt/rustup \
    CARGO_HOME=/opt/cargo \
    PATH=/opt/cargo/bin:$PATH \
    HOME=/home/runner \
    RUNNER_ALLOW_RUNASROOT=1

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential ca-certificates curl git jq libssl-dev pkg-config unzip \
    && rm -rf /var/lib/apt/lists/*

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --no-modify-path --profile minimal --default-toolchain 1.100.1 --component clippy,rustfmt \
    && rustc --version && cargo --version && cargo clippy --version

RUN curl -fsSL https://deb.nodesource.com/setup_24.x | bash - \
    && apt-get install -y --no-install-recommends nodejs \
    && rm -rf /var/lib/apt/lists/* \
    && node --version && npm --version

COPY entrypoint.sh /usr/local/bin/nuralink-runner-entrypoint
RUN chmod 0755 /usr/local/bin/nuralink-runner-entrypoint

WORKDIR /home/runner
ENTRYPOINT ["/usr/local/bin/nuralink-runner-entrypoint"]
