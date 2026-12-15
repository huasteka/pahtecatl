# Pahtecatl

[![CircleCI](https://dl.circleci.com/status-badge/img/gh/huasteka/pahtecatl/tree/main.svg?style=svg)](https://dl.circleci.com/status-badge/redirect/gh/huasteka/pahtecatl/tree/main)
[![codecov](https://codecov.io/gh/huasteka/pahtecatl/branch/main/graph/badge.svg)](https://codecov.io/gh/huasteka/pahtecatl)

Pahtecatl is a simple open source Gateway API to coordinate microservices access, developed with [Rust](https://www.rust-lang.org/).

## Setup

- [Rust](https://www.rust-lang.org/learn/get-started) (1.95 or newer)

## Installation

To download and build the project, open a terminal and execute:

```sh
git clone https://github.com/huasteka/pahtecatl.git
cd pahtecatl
cargo build
```

__Cargo__ is the dependency manager that is installed together with __Rust__. 

## Configuration

To configure the API service proxy modify `config/default.toml` file:

```toml
[server]
listen = "0.0.0.0:9705" # optional

[proxies.{serviceName}]
target_service = "{scheme://host}"
target_port = {servicePort}
```

`config/{APP_ENV}.toml` is layered on top when `APP_ENV` is set (the Docker image sets `development`).
Environment variables override both, with `__` between the levels:

```sh
APP__PROXIES__AUTH__TARGET_PORT=1337
APP__SERVER__LISTEN=127.0.0.1:8000
```

## Tests

To execute all tests, open a terminal and execute:

```sh
cargo test
```

## Run

To run the application, open a terminal and execute:

```sh
cargo run
```

The application will be served at `http://localhost:9705`.

## License

Pahtecatl is Copyright © 2024 Huasteka.

It is free software, and may be redistributed under the terms specified in the [LICENSE.md](LICENSE.md)
