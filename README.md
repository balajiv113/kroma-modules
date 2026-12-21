# Kroma Modules

Independent modules for [Kroma](https://github.com/kromatv/kroma), published to one signed registry. Each module has its own version and release history.

## Install

In **Admin → Modules → Registries**, add **Kroma Modules** and paste this URL:

```text
https://balajiv113.github.io/kroma-modules/registry.json
```

Keep the official registry enabled. Refresh the store and install the modules you want. For a module you previously uploaded, review the update and accept the new registry source.

## Available modules

| Module | What it does |
| --- | --- |
| Tamil Indexer | Matches new releases to TMDB and answers searches through the official Indexers module. |
| [Library Cleanup](modules/io.balajiv113.cleanup/README.md) | Unfollows and permanently deletes watched episodes after a retention period. Off by default. |

For Tamil Indexer, use Kroma 0.1.39 or later. The reference setup uses Indexers 0.4.73, Downloads 0.7.60 and Acquisition 0.5.61. Under **Admin → Indexers**, add Tamil Indexer, set the site URL and test it. If you already have an entry, test that entry instead.

## Build and release

Use Git, Bash, rsync, Bun 1.4.4 and rustup. Run `./build.sh` to test, check and package all modules, or `./build.sh <module-id>` for one. Bundles and checksums go to `dist/<module-id>/`.

To add a module, put its source under `modules/<module-id>/`. The directory name must match the manifest ID. Include `module.json`, a Rust workspace under `server/` with its lockfile, and any assets, migrations and point contracts. The script stages each module in a checkout of the upstream commit pinned in `kroma-version`. Use that checkout for SDK dependencies and lockfile updates.

Push changes to `main`. Once CI passes, tag the commit using the module's ID and manifest version. For example:

```bash
git tag io.example.notes@0.1.0
git push origin io.example.notes@0.1.0
```

The release job checks the tag against the manifest and runs [Kroma publish](https://github.com/kromatv/kroma/blob/8a8596aec2e6a63366646bb3e960c5e083d7d26f/docs/modules/publishing.md) on that module alone. It creates the release and updates `gh-pages` with the combined catalog. Use a new version for every changed bundle. Keep the original signing key backed up outside the repository and use the same key in the `KROMA_SIGNING_KEY` Actions secret.

GitHub [does not automatically build Pages for pushes made with the workflow token](https://docs.github.com/en/pages/getting-started-with-github-pages/configuring-a-publishing-source-for-your-github-pages-site), so the release job [requests a Pages build](https://docs.github.com/en/rest/pages/pages#request-a-github-pages-build).
