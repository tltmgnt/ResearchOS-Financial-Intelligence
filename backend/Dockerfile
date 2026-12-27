FROM rust:1.100-bookworm AS build
WORKDIR /app
COPY backend/Cargo.toml backend/Cargo.lock ./
COPY backend/src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 researchos
COPY --from=build /app/target/release/researchos_backend /usr/local/bin/researchos
USER 10001
ENV LISTEN_ADDR=0.0.0.0:3000
EXPOSE 3000
CMD ["researchos"]
