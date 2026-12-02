# smbcloud-mail

Mail routing support crate for smbCloud Mail.

## About

`smbcloud-mail` provides the shared mail API client layer used by the smbCloud CLI for mail apps, inbox routes, test delivery, and inbound message inspection.

## Billing

A Mail app needs an active plan before it can be set up. Until then, calls that change its setup (creating or updating an inbox, sending a test email) fail with HTTP 402 and a message asking you to choose a plan. `MailApp::billing_active` reports the state, and the MX value, bucket name and Lambda config are empty while it is `false`.

For the wider product story, visit [smbCloud](https://smbcloud.xyz/).

## License

Apache-2.0

## Copyright

© 2026 Seto Elkahfi ([smbCloud](https://smbcloud.xyz)). Distributed by [Splitfire AB](https://5mb.app).
