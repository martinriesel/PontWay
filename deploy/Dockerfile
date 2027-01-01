FROM rust:1.101.0-slim-trixie@sha256:80ef3a39857119e38e07dec5b547e64e0834a0454a94786fd3b4addf82d18f97 AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p pontway-connector && mkdir /empty

FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
COPY --from=build /src/target/release/pontway-connector /usr/local/bin/pontway-connector
# A new named volume copies this folder's owner, so the non-root user can write its key.
COPY --from=build --chown=nonroot:nonroot /empty /data
VOLUME /data
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/pontway-connector"]
