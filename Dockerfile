#build stage
FROM rust:slim AS builder
WORKDIR /app

#install dependencies for sqlx (openssl/libpq)
RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

#copy manifests first for dependency caching
COPY Cargo.toml Cargo.lock* ./

#create dummy main.rs to build dependencies (cache layer)
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release 2>/dev/null || true

#copy actual source code
COPY src/ src/
COPY migrations/ migrations/

#force rebuild with actual source
RUN touch src/main.rs
RUN cargo build --release

#runtime stage
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates libssl3 && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/seneschal-api /usr/local/bin/
COPY migrations/ /app/migrations/
WORKDIR /app
EXPOSE 8080
CMD ["seneschal-api"]
