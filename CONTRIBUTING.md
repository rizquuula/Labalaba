# Contributing to Labalaba

Labalaba welcomes bug reports, documentation fixes and changes to the desktop app, CLI and daemon.

## Report a problem

Search the [issue tracker](https://github.com/rizquuula/Labalaba/issues) before opening an issue. For a bug, include your Labalaba version, operating system and architecture, the client you used, steps to reproduce the problem, and what you expected and observed. Remove tokens, environment values and private paths from logs and screenshots.

Report suspected security vulnerabilities privately using the [security policy](SECURITY.md).

## Make a change

Use the [development guide](docs/en/development.md) to set up your toolchain, find the relevant code and choose local checks. The [repository guide](AGENTS.md) describes how the desktop app and CLI share the daemon and which behaviors they must preserve. For documentation changes, follow the [site instructions](docs/README.md).

When testing process behavior, use disposable tasks, a separate data directory and a free loopback port. The [CLI integration tests](crates/daemon/tests/cli.rs) show how to isolate the daemon and clean it up after a test.

## Open a pull request

Keep the diff focused and update the relevant guides when behavior changes. Run the [checks for your change](AGENTS.md#verify-the-change) locally. GitHub Actions runs on stable release tags only.

In your pull request, explain the change, link any related issue and list the checks you ran, including the platforms you tested and any verification limits. For visible desktop changes, include a screenshot with sample data if it helps reviewers.
