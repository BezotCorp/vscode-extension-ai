# Release pipeline

The release orchestrator runs after a push to main and can also be
started manually.

Semantic-release determines the next version. The release bot
prepares package.json and CHANGELOG.md on release/pending. The
versioning pull request must pass all supported platform CI controls
before it is merged.

The merge commit is verified against the original source and the
prepared release commit. The version tag is created on this merge
commit. An interrupted versioning operation can recover a missing
tag from the historical merge commit.

All platform-specific VSIX packages are built from the tagged commit.
The Rust release-preparer validates the platform states, package
digests, manifest and translations before GitHub delivery.

The GitHub Release contains the official VSIX packages. Assets are
uploaded and verified before the release is finalized. An incomplete
draft can be recovered before finalization. Published release assets
are never replaced.

The distribution worker downloads the official VSIX packages from
the finalized GitHub Release and verifies their digests before
publishing to Visual Studio Marketplace and Open VSX.

Both registries use trusted publishing and skip already published
versions. Distribution is attempted even when no new version is
required. A completed GitHub Release does not require rebuilding
its packages for another distribution attempt.

When a new version is required, the new version takes precedence
over distribution of older versions.

After successful GitHub delivery, or when the current GitHub Release
already exists, main is synchronized into dev through a pull request.
External registry distribution does not block this synchronization.

No release operation force-pushes or commits directly to main.
