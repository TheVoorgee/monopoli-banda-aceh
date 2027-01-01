FROM rust:1-alpine AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY web ./web
RUN cargo build --release --locked

# Binary statis dan aset web sudah ter-embed, jadi image akhir tidak butuh apa-apa lagi
FROM scratch
ARG APP_VERSION=dev
ENV APP_VERSION=$APP_VERSION
COPY --from=build /app/target/release/monopoli-banda-aceh /monopoli-banda-aceh
USER 1000:1000
EXPOSE 3000
ENTRYPOINT ["/monopoli-banda-aceh"]
