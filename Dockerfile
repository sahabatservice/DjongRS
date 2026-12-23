# DjongRS zero-dependency multi-stage production container
# Compiles a release binary using only the Rust standard library (zero crates).

FROM rust:1-alpine AS build

WORKDIR /src

# Copy Cargo manifest, library source, and examples
COPY Cargo.toml ./
COPY src ./src
COPY examples ./examples

# Build optimized release binary with zero external crate dependencies
RUN cargo build --release --example hello_rpc

FROM alpine:3.21 AS runtime

ENV DJONG_ENV=production \
    PORT=8080

# Create a dedicated non-root system user
RUN adduser -S -D -H djong

WORKDIR /app

COPY --from=build /src/target/release/examples/hello_rpc /usr/local/bin/djong-app

USER djong

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD wget -q --spider http://127.0.0.1:8080/__djong/health || exit 1

ENTRYPOINT ["/usr/local/bin/djong-app"]
