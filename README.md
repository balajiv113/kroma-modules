# Tamil Indexer

Tamil Indexer is an independent search engine for Kroma. It matches releases to TMDB, stores the results locally and answers searches through the official Indexers module.

## Install

Use Kroma 0.1.39 or later. The reference setup uses Indexers 0.4.73, Downloads 0.7.60 and Acquisition 0.5.61.

1. In **Admin → Modules → Registries**, add **Tamil Indexer** with this URL:

   ```text
   https://balajiv113.github.io/kroma-indexer/registry.json
   ```

2. Refresh the module store, install Tamil Indexer and enable it. If you previously uploaded the module, review the update and accept the new registry source.
3. In **Admin → Indexers**, add Tamil Indexer and set the site URL. Test the indexer and save it. If you already have an entry, test that entry instead.

The module ID stays `tv.kroma.tamilmv`. The registry serves only this module. Keep the official Kroma registry enabled.

## Build

Use Git, Bash, Bun 1.4.4 and rustup. Run from this repository:

```bash
./build.sh
```

The script fetches the commit in `kroma-version` into `.build/kroma` for the SDK, SQLite guest and episode parser. It stages the source, runs the Rust tests and Kroma checks, then writes `dist/tv.kroma.tamilmv.kmod`. To update the pin, review the indexer contract and run the build again.

## Release

Set the new version in `module.json` and `server/Cargo.toml`, refresh `server/Cargo.lock` in the staged Kroma tree, and push the changes to `main`. After CI passes, tag that commit with the manifest version:

```bash
git tag v0.1.2
git push origin v0.1.2
```

The workflow uses [Kroma publish](https://github.com/kromatv/kroma/blob/8a8596aec2e6a63366646bb3e960c5e083d7d26f/docs/modules/publishing.md) to sign the bundle, create a GitHub release and update `gh-pages`. Keep the original signing key backed up outside the repository. The Actions secret `KROMA_SIGNING_KEY` must contain that same key for future updates.

GitHub [does not automatically build Pages for pushes made with the workflow token](https://docs.github.com/en/pages/getting-started-with-github-pages/configuring-a-publishing-source-for-your-github-pages-site), so the release step [requests a Pages build](https://docs.github.com/en/rest/pages/pages#request-a-github-pages-build).
