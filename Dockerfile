# syntax=docker/dockerfile:1
ARG RUST_VERSION=1.100.0
FROM rust:${RUST_VERSION}-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends cmake pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY . .
RUN --mount=type=cache,id=rust-gcp-bootstrap-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=rust-gcp-bootstrap-target-amd64,target=/build/target \
    cargo build --workspace --release --locked \
    && mkdir /output \
    && cp target/release/api target/release/async_pubsub_fn target/release/async_cloud_tasks_fn target/release/sync_fn target/release/batch_fn /output/

FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app
COPY --from=build /usr/lib/x86_64-linux-gnu/libssl.so.3 /usr/lib/x86_64-linux-gnu/libcrypto.so.3 /usr/lib/x86_64-linux-gnu/
COPY --from=build /output/ /app/
USER 65532:65532
ENV PORT=8080
EXPOSE 8080
CMD ["/app/api"]
