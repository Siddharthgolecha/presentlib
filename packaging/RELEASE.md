# Releasing presentlib

1. Check the candidate on main and the release branch. Both must point at the same green commit. Set the changelog date to the planned tag date. Run the following from the root with Python 3.11+.

   ```sh
   cargo metadata --locked --no-deps --format-version 1
   python3 scripts/extract-release-notes.py v0.10.0 > /tmp/presentlib-notes.md
   python3 -m unittest discover -s scripts
   ```

2. On Apple Silicon and Intel Macs with their native Rust toolchains, run
   `bash scripts/package-macos.sh` at that commit. Compare the printed Git hashes.
   Collect the two archives from `target/dist/v0.10.0/` in one directory.
   Run `shasum -a 256 presentlib-*.tar.gz > SHA256SUMS` there and check both
   hashes against the builds. Keep the binaries unchanged.

3. After release approval, create an annotated tag at the verified commit and
   push the tag. The Docs workflow builds the tagged site. Create a draft
   GitHub release using the existing tag, the extracted notes, both archives and
   `SHA256SUMS`. Check the downloads before publishing. Publishing the release
   triggers the release notes sync. A tag alone does not upload binaries.

4. Once both URLs work, update the version and both SHA-256 values together in
   `packaging/homebrew/presentlib.rb` and the Homebrew tap. Run
   `brew test presentlib` on both architectures. Keep the previous formula
   available until the replacement archives are public.
