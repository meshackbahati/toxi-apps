FROM rust:slim AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
COPY public ./public
COPY templates ./templates
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=build /app/target/release/hopper /app/hopper
COPY templates /app/templates
ENV HOPPER_HOST=0.0.0.0
EXPOSE 9860
CMD ["/app/hopper"]
