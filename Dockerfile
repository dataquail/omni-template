# The native server (ADR-0045): `omni-server` and the `migrate` bin on a distroless, non-root base.
# docker build -t omni-server . && docker run --env-file .env -p 3001:3001 omni-server
FROM public.ecr.aws/docker/library/rust:1.100.1-bookworm AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --locked --profile release-native -p platform-native -p database --bins \
    && mkdir /out \
    && cp target/release-native/omni-server target/release-native/migrate /out/

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /out/omni-server /out/migrate /usr/local/bin/
ENV PORT=3001
EXPOSE 3001
USER nonroot
ENTRYPOINT ["/usr/local/bin/omni-server"]
