<!-- LOGO -->
<h1>
<p align="center">
  <img src="https://raw.githubusercontent.com/smbcloudXYZ/smbcloud-ascapi/d0b9b2dbe3af35292cbfa80497a89cd9c631c916/docs/assets/smbcloud-mark.png" alt="Logo" width="128">
  <br>smbCloud SDK Auth
</h1>
  <p align="center">
    Browser auth SDK for smbCloud.
    <br />
    <a href="README.md#about">About</a>
    ·
    <a href="README.md#install">Install</a>
    ·
    <a href="README.md#usage">Usage</a>
    ·
    <a href="README.md#license">License</a>
  </p>
</p>

## About

`@smbcloud/sdk-auth` is the browser SDK for smbCloud Auth. It wraps the shared Rust auth crate through WebAssembly so browser apps can use the same auth API as other smbCloud clients.

Current exported browser APIs include:

- `signup_with_client`
- `login_with_client`
- `logout_with_client`
- `me_with_client`
- `remove_with_client`
- `Environment`

## Install

```bash
npm install @smbcloud/sdk-auth
```

## Usage

```js
import init, {
  Environment,
  login_with_client,
  signup_with_client,
} from "@smbcloud/sdk-auth";

await init();

await signup_with_client(
  Environment.Production,
  "app-id",
  "app-secret",
  "name@example.com",
  "password123",
);
```

## Local packaging

From `sdk/npm/smbcloud-auth`:

```bash
npm run prepare:package
npm run pack:dry-run
```

This builds the wasm crate, stages the generated artifacts into the npm package folder, and lets you check the publish payload before release.

More browser and platform docs live in the [smbCloud developer docs](https://smbcloud.xyz/posts).

## License

Apache-2.0

## Copyright

© 2026 Seto Elkahfi ([smbCloud](https://smbcloud.xyz)). Distributed by [Splitfire AB](https://5mb.app).
