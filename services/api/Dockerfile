# Hosted Sanctifier API (services/api). Build from the repository root:
#   docker build -f services/api/Dockerfile .
ARG RUST_VERSION=1.98
FROM rust:${RUST_VERSION}-bookworm AS builder
WORKDIR /app
COPY . .
ARG RAILWAY_GIT_COMMIT_SHA=unknown
ENV SOURCE_COMMIT=${RAILWAY_GIT_COMMIT_SHA}
RUN cargo build --profile api --locked -p sanctifier-api \
    && install -D -m 0755 target/api/sanctifier-api /out/sanctifier-api

FROM gcr.io/distroless/cc-debian12:nonroot
LABEL org.opencontainers.image.title="sanctifier-api" \
      org.opencontainers.image.source="https://github.com/HyperSafeD/Sanctifier" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0"
COPY --from=builder /out/sanctifier-api /usr/local/bin/sanctifier-api
USER nonroot:nonroot
ENV PORT=8080
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/sanctifier-api"]
