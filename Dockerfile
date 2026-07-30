# Multi-stage build: compile Rust, then copy minimal binary
FROM rust:1.85-slim-bookworm AS builder

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY crates/ ./crates/
COPY Cargo.toml ./

RUN cargo build --release --bin mc-scanner && \
    cp target/release/mc-scanner /mc-scanner

# Runtime image
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y ca-certificates libssl3 && rm -rf /var/lib/apt/lists/*

COPY --from=builder /mc-scanner /usr/local/bin/mc-scanner

EXPOSE 9123

ENTRYPOINT ["mc-scanner"]
CMD ["--host", "0.0.0.0", "--port", "9123"]
