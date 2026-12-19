# Security policy

## Report a vulnerability privately

[Submit a private report on GitHub](https://github.com/rizquuula/Labalaba/security/advisories/new).
Keep sensitive details out of public issues, pull requests and discussions.

Include the following details when available.

- The Labalaba version, operating system, CPU architecture and installation method.
- The component involved, such as the desktop app, CLI, daemon or updater. If the client and daemon versions differ, include both.
- The permissions needed, what you expected, what happened and who could be affected.
- Steps to reproduce with a disposable task and fictional data. For an update issue, include the starting and target versions and the package type.

Remove bearer tokens, WebSocket query strings, command arguments, environment values and private paths from logs and screenshots. Avoid uploading raw task files or the contents of your data directory.

## Protect your local daemon

The desktop app and CLI share a daemon that can launch commands under your account. Keep it on loopback and protect the [data directory](docs/en/configuration-files.md), especially `daemon.token`. A WebSocket log URL can also contain the token.

The [local API guide](docs/en/api.md) explains authentication. For remote use, connect over SSH and run the [CLI](docs/en/command-line.md) on the host. For ordinary bugs and feature requests, see [Contributing](CONTRIBUTING.md).
