# Labalaba documentation

[Open the documentation site](https://rizquuula.github.io/Labalaba/) or [browse the English guides on GitHub](./en/README.md). The [Indonesian guides](./id/README.md) cover an earlier version.

## Work on the site

Use Node.js 22 and npm. From the repository root, run the following commands.

```sh
npm --prefix docs ci
npm --prefix docs run dev
```

Open the local address printed by VitePress, including the `/Labalaba/` project path. Edit the Markdown in `docs/en/`. Add new guides to `docs/.vitepress/config.mts` and the [guide index](./en/README.md). Use relative `.md` links so the same pages work on GitHub.

```sh
npm --prefix docs run build
npm --prefix docs run preview
```

The static site is generated in `docs/.vitepress/dist/`. Check the preview in both themes and test local search before publishing. Only the English source directory and the shared public assets under `assets/` are used for the site.

## Publishing

The [release workflow](../.github/workflows/release.yml) publishes the documentation after the desktop release succeeds. The Pages environment must allow version tags. Normal branch pushes and pull requests leave the live site unchanged.
