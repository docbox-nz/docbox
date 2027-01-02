# Chef setup base layer
FROM rust:1.100.1-slim-trixie AS chef
RUN cargo install cargo-chef --locked
WORKDIR /app

# Planner layer to setup crates and dependencies
FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# Builder layer to actually build all the dependencies
FROM chef AS builder
RUN update-ca-certificates
COPY --from=planner /app/recipe.json recipe.json
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    cargo chef cook --release --recipe-path recipe.json

COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/app/target \
    cargo build --release -p docbox && cp /app/target/release/docbox /docbox

# Runner layer
FROM debian:trixie-slim AS runner

# Set environment variables to avoid interaction during installation
ENV DEBIAN_FRONTEND=noninteractive

WORKDIR /app

# Install necessary tools
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates poppler-utils \
    && update-ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Copy the built binary
COPY --from=builder /docbox ./

EXPOSE 8080

CMD ["/app/docbox"]
