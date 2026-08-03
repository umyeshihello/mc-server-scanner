FROM lukemathwalker/cargo-chef:latest-rust-1 AS chef
WORKDIR /app

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json
COPY . .
RUN cargo build --release --bin mc-scanner && \
    cp target/release/mc-scanner /mc-scanner

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y ca-certificates libssl3 iputils-ping && rm -rf /var/lib/apt/lists/*
COPY --from=builder /mc-scanner /usr/local/bin/mc-scanner
EXPOSE 9123
ENTRYPOINT ["mc-scanner"]
# Bind all interfaces — the scanner runs inside gluetun's netns and must be
# reachable via the bridge IP (172.18.0.10); gluetun's firewall restricts
# VPN-side input to port 9123.
CMD ["--host", "0.0.0.0", "--port", "9123"]
