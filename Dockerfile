# Build stage
# Stay on bookworm: the binary must run against the glibc of distroless cc-debian12
FROM rust:1.100-bookworm AS builder

ENV APP_HOME=/home/pahtecatl/app
 
WORKDIR ${APP_HOME}

COPY Cargo.* .
COPY ./config ./config
COPY ./src ./src

RUN cargo build --release

RUN strip ./target/release/pahtecatl
 
# Final run stage
FROM gcr.io/distroless/cc-debian12 AS runner

ENV APP_HOME=/home/pahtecatl/app
# The image is meant for the Compose stack; override to use other config files
ENV APP_ENV=development

WORKDIR ${APP_HOME}

COPY --from=builder ${APP_HOME}/config ./config

COPY --from=builder ${APP_HOME}/target/release/pahtecatl .

EXPOSE 9705

ENTRYPOINT ["./pahtecatl"]
