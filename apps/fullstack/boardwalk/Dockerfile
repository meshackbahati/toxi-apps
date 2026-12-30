FROM rust:slim AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=build /app/target/release/boardwalk /app/boardwalk
COPY templates /app/templates
COPY static /app/static
ENV BW_HOST=0.0.0.0 BW_ROOT=/app BW_SKIP_H2=1
EXPOSE 9750
CMD ["/app/boardwalk"]
