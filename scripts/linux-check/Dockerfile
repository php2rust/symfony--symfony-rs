# Cache tool installation, never the source tree or acceptance build artifacts.
FROM rust@sha256:f6c4a35d21dbb3c89d7a8d056c193e94fc09037f2b58dd858b09c39a47dd02d7

# curl-sys builds against the system OpenSSL on Linux (http-client's
# CurlHttpClient, as PHP's curl extension uses it).
RUN apt-get update \
    && apt-get install --yes --no-install-recommends pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/*

RUN rustup toolchain install 1.101.0 --profile minimal --component rustfmt --component clippy \
    && rustup default 1.101.0 \
    && useradd --create-home --uid 1000 check \
    && mkdir -p /work /cache/cargo /cache/target \
    && chown -R check:check /work /cache

# Dependencies build without debug info: less memory and disk, same speed.
# Cargo reads this file for every build below /.
RUN mkdir -p /.cargo && printf '%s\n' \
        '[profile.dev.package."*"]' 'debug = false' \
        '[profile.test.package."*"]' 'debug = false' > /.cargo/config.toml

COPY run.sh /usr/local/bin/linux-check
ENV CARGO_HOME=/cache/cargo
WORKDIR /work
USER check
ENTRYPOINT ["bash", "/usr/local/bin/linux-check"]
