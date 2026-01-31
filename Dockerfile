
FROM rust:1.85-slim-bookworm AS builder

WORKDIR /app


RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*


COPY Cargo.toml Cargo.lock ./

RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release
RUN rm -rf src


COPY src ./src


RUN BUILD_TIMESTAMP=$(date -u +"%Y-%m-%dT%H:%M:%SZ") && \
    touch src/main.rs && \
    cargo build --release


FROM debian:bookworm-slim

WORKDIR /app


RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    curl \
    && rm -rf /var/lib/apt/lists/*


COPY --from=builder /app/target/release/murdoch /app/murdoch


COPY web ./web


RUN useradd -m -u 1000 murdoch && chown -R murdoch:murdoch /app
USER murdoch


EXPOSE 8080 8081


HEALTHCHECK --interval=30s --timeout=10s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8081/health || exit 1

CMD ["/app/murdoch"]
