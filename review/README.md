# Review target · v0.2.0-research

The [GitHub prerelease](https://github.com/Mklevns/leech24/releases/tag/v0.2.0-research) identifies the snapshot. Review that tag rather than a moving branch. The scope is the five Rust crates and tests, scripts, CI definitions and accompanying research records. No independent audit or production approval is implied.

## Verify the download

Download all custom assets into one directory. The SHA-256 list covers the named source tarball, COMMIT, TREE.txt and the separately rendered paper. GitHub also offers automatic source downloads with different packaging. Use the named tarball below.

```bash
sha256sum -c SHA256SUMS
gzip -dk leech24-v0.2.0-research.tar.gz
git get-tar-commit-id < leech24-v0.2.0-research.tar | diff - COMMIT
tar -xf leech24-v0.2.0-research.tar
cd leech24-v0.2.0-research
cargo test --workspace --release --locked
```

Compare COMMIT with the resolved tag in a trusted clone. Checksums detect byte changes and are not a signed attestation. TREE.txt lists the Git modes, object IDs and paths of tracked files. From the clone, reproduce the source bundle with the same Git and gzip versions.

```bash
git fetch origin tag v0.2.0-research
git rev-parse 'v0.2.0-research^{commit}'
bash scripts/release.sh v0.2.0-research dist
(cd dist && sha256sum -c SHA256SUMS)
```

The packaging script exports committed files only. It omits build outputs and the generated PDF. To render the paper in a separate Python environment, install reportlab==4.4.9 and run `python3 research/render.py`. The renderer writes research/paper.pdf. Release publication adds that file to the asset checksums.

## Reproduce the evidence

* Read the [paper](../research/paper.md), [wire specification](../research/specification.md) and [machine-readable parameters](../research/parameters.json).
* Use [Cargo.lock](../Cargo.lock) for dependency versions and registry checksums. The release verification environment is recorded in [environment.txt](environment.txt). The toolchain record describes the local run. CI exercises other hosts.
* Run `cargo run --locked --quiet -p leech24-kem --example review_vectors | diff - crates/leech24-kem/tests/vectors/research.txt` on Linux. The included secret values are public test data. Never use them for live exchanges.
* Run `bash scripts/verify.sh --tests-only` on Linux x86-64 for the full verification matrix. The release preparation run passed 70 Rust executions and 11 Python tests. The 80 NIST samples form one Rust test per configuration.
* Follow the [benchmark guide](../docs/reproduction.md) for an independent run. Compare against [P2 measurements](../verification/metrics.json) only on compatible hardware. These measurements predate this release. Keep new records in a separate directory.

## Change control

Keep this tag and its assets fixed. Report issues with the tag, full commit, platform, command, expected outcome and observed result. Use public test inputs only. Send sensitive reports through a private channel agreed with the maintainer.

For a change, open a separate branch and describe the affected interfaces, expected wire compatibility and evidence. Include regression tests. Explain any vector changes and keep prior results available. Review the diff and require successful verification and benchmark jobs before selecting a new release commit. Publish corrections under a new version with a changelog and fresh checksums. Record independent findings separately from maintainer test results.
