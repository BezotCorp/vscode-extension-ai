# Release pipeline

The release orchestrator runs after a push to main and can also be
started manually.

Semantic-release determines the next version once. The release bot
prepares package.json and CHANGELOG.md on release/pending. The
versioning pull request must pass all supported platform CI controls
before it is merged.

The merge commit is verified against the original source and the
prepared release commit. All platform-specific VSIX packages are built from this
immutable merge commit.

The Rust release-preparer validates the platform states, package
digests, manifest and translations before publication.

The Marketplace and Open VSX publications use trusted publishing and
skip already published versions. The GitHub tag is created only after
both registries succeed.

GitHub release assets are uploaded without replacing existing assets.
Existing asset digests must match the verified packages.

An interrupted release can be resumed from its prepared merge commit.
A conflicting tag or unexpected release branch stops the pipeline.

After successful publication, or when no release is required, main is
synchronized into dev through a pull request.

No release operation force-pushes or commits directly to main.
