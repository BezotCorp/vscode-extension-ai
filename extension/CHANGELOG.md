# [2.1.0](https://github.com/BezotCorp/vscode-extension-ai/compare/v2.0.0...v2.1.0) (2027-01-01)

### Features

- add comparative release analysis ([d365ce1](https://github.com/BezotCorp/vscode-extension-ai/commit/d365ce1fd79ea089c06e8a962dfbddaea7158294))
- add neural repository instruction guidance ([490114c](https://github.com/BezotCorp/vscode-extension-ai/commit/490114c55f4ec7b74d68d4428e381d86c56a773b))
- add Node code validation and testing ([0dacaa7](https://github.com/BezotCorp/vscode-extension-ai/commit/0dacaa7db73298d1b1e3418e5df3b7401f3f6817))
- add repository capability model ([d99c351](https://github.com/BezotCorp/vscode-extension-ai/commit/d99c35171f8d9070074aa36d2960c8a2bfcf7320))
- add repository-aware development guidance ([8cc1e36](https://github.com/BezotCorp/vscode-extension-ai/commit/8cc1e36c11e9d1560df002f093c9bb9fb2f4a3b5))
- add repository-aware release analysis ([83cb867](https://github.com/BezotCorp/vscode-extension-ai/commit/83cb86796d28d02af95a7949f0baa5192ea90242))
- add semantic code formatting ([31f4f01](https://github.com/BezotCorp/vscode-extension-ai/commit/31f4f01b9b324d3a1bce2a84efaa6c7a98f692d5))
- add semantic code testing ([34f3b7b](https://github.com/BezotCorp/vscode-extension-ai/commit/34f3b7bff2e363223dd793cf9f5e7711b0826c7d))
- add targeted Rust code validation ([3193084](https://github.com/BezotCorp/vscode-extension-ai/commit/319308410c231e4159c874806ffac093120331cc))
- build shared security hub libraries and Rust-to-TypeScript pipeline ([68f37db](https://github.com/BezotCorp/vscode-extension-ai/commit/68f37db8d694434a5f0b0a2939d1590ea5b5b6c9))
- extend Rust to TypeScript semantic coverage ([804d9fa](https://github.com/BezotCorp/vscode-extension-ai/commit/804d9fa659e5c2505119089723d43350aafa857d)), references [#74](https://github.com/BezotCorp/vscode-extension-ai/issues/74)
- optimize context reinjection using file versions ([5eba8c6](https://github.com/BezotCorp/vscode-extension-ai/commit/5eba8c6fcab4b030914b81e68f9f96a8b146f111))
- overhaul language transpiler architecture and Rust-to-TypeScript generation ([84f18b6](https://github.com/BezotCorp/vscode-extension-ai/commit/84f18b68b629c2e6054aa72ae6b17705bac349b9)), closes [#74](https://github.com/BezotCorp/vscode-extension-ai/issues/74)
- shared tool authorization, concurrent security hub sessions and independent registry distribution ([02b9096](https://github.com/BezotCorp/vscode-extension-ai/commit/02b909681ee190623bb07462f0ca206e2bf63858)), closes [#76](https://github.com/BezotCorp/vscode-extension-ai/issues/76) [#77](https://github.com/BezotCorp/vscode-extension-ai/issues/77) [#79](https://github.com/BezotCorp/vscode-extension-ai/issues/79), references [#75](https://github.com/BezotCorp/vscode-extension-ai/issues/75) [#78](https://github.com/BezotCorp/vscode-extension-ai/issues/78)

# [2.0.0](https://github.com/BezotCorp/vscode-extension-ai/compare/v1.8.0...v2.0.0) (2026-11-20)

### Features

- add assistant response copying ([7ba8c8a](https://github.com/BezotCorp/vscode-extension-ai/commit/7ba8c8a329c7dc5fac8439ce22b597fa15864cc2))
- expand tools and add resource permissions, chat management and FR/EN localization ([3064ef6](https://github.com/BezotCorp/vscode-extension-ai/commit/3064ef6731173d804c83614b2f0a273dd9277d82))
- integrate AI tools, MCP and permission management ([76ca3c9](https://github.com/BezotCorp/vscode-extension-ai/commit/76ca3c999ea3f296aba63557acd95aad41491746))
- overhaul AI tool architecture and execution safety ([ef9c346](https://github.com/BezotCorp/vscode-extension-ai/commit/ef9c346ad2ca7a8ab34fc7b200c580f8cd49abb9))
- persist file observations with tool calls ([701ca67](https://github.com/BezotCorp/vscode-extension-ai/commit/701ca67c2ada9c4d3b801e7dfbd59ae63254e827))
- redesign file tools and access safety ([077314b](https://github.com/BezotCorp/vscode-extension-ai/commit/077314b81e0025ce13177c2b818e9c49b3b6157a))

### BREAKING CHANGES

- remove workspace-scoped tool permissions, the contextMode setting, context selection controls, and the selectedText and workspaceTree tools. Existing workspace-scoped permission decisions are discarded when upgrading.

# [1.8.0](https://github.com/Bezot-Corp/vscode-extension-ai/compare/v1.7.0...v1.8.0) (2026-06-08)

### Bug Fixes

- handle missing active chat session ([efbbe4d](https://github.com/Bezot-Corp/vscode-extension-ai/commit/efbbe4d1efc24a3ede5d633296f9e4bc0197c88d))

### Features

- add model management ([60c6468](https://github.com/Bezot-Corp/vscode-extension-ai/commit/60c646880a9f50084fce3591b2aecfe83c70cbe9))
- add model management ([bd3216d](https://github.com/Bezot-Corp/vscode-extension-ai/commit/bd3216d2ed9f19e736c9eb2d7c9546b2e7bbd25d))

# [1.7.0](https://github.com/Bezot-Corp/vscode-extension-ai/compare/v1.6.0...v1.7.0) (2026-06-08)

### Features

- add chat store and session management ([4265cf1](https://github.com/Bezot-Corp/vscode-extension-ai/commit/4265cf1b839fc4d8360cd0fdd4b3642250f71b9f))

# [1.6.0](https://github.com/Bezot-Corp/vscode-extension-ai/compare/v1.5.0...v1.6.0) (2026-06-08)

### Features

- add patch diff rendering ([99fee74](https://github.com/Bezot-Corp/vscode-extension-ai/commit/99fee74aedcfe08ed066043c09d044c5021749dc))

# [1.5.0](https://github.com/Bezot-Corp/vscode-extension-ai/compare/v1.4.0...v1.5.0) (2026-06-08)

### Features

- add diff preview for patches ([d67e0f8](https://github.com/Bezot-Corp/vscode-extension-ai/commit/d67e0f8b97c0797bc6025e47445c2f040644afde))

# [1.4.0](https://github.com/Bezot-Corp/vscode-extension-ai/compare/v1.3.0...v1.4.0) (2026-06-08)

### Features

- apply patch previews ([03b9d8e](https://github.com/Bezot-Corp/vscode-extension-ai/commit/03b9d8ed2ce971de1fe6b665c49ae69cc2b53a42))

# [1.3.0](https://github.com/Bezot-Corp/vscode-extension-ai/compare/v1.2.0...v1.3.0) (2026-06-08)

### Features

- improve bridge server resilience ([de51ab1](https://github.com/Bezot-Corp/vscode-extension-ai/commit/de51ab1287803f51a4a4cb9aba566e4f4bb8736e))

# [1.2.0](https://github.com/Bezot-Corp/vscode-extension-ai/compare/v1.1.0...v1.2.0) (2026-06-08)

### Features

- add patch preview UI ([5b9d07a](https://github.com/Bezot-Corp/vscode-extension-ai/commit/5b9d07a5a3e10d905b0f84680827d7755c6ab398))

# [1.1.0](https://github.com/Bezot-Corp/vscode-extension-ai/compare/v1.0.0...v1.1.0) (2026-06-08)

### Features

- add active file context controls ([c8b61c4](https://github.com/Bezot-Corp/vscode-extension-ai/commit/c8b61c41df9d46666f3eeddb917035f8089572d5))
- add agent tool foundations ([7612925](https://github.com/Bezot-Corp/vscode-extension-ai/commit/7612925332afb691a12048046ae57df87cc14c63))
- add assistant workflow foundation ([9115f73](https://github.com/Bezot-Corp/vscode-extension-ai/commit/9115f734ec19d785ade4cc5d7e7542beaf910fb2))
- add backend connection status ([76ea580](https://github.com/Bezot-Corp/vscode-extension-ai/commit/76ea580efd465f0f697159eb93a9af2aa5fd5216))
- add chat welcome screen and settings command ([16fec4d](https://github.com/Bezot-Corp/vscode-extension-ai/commit/16fec4d836c11378ea8ac532f1b7495c2a0ab950))
- add configurable backend support ([3d4fa2e](https://github.com/Bezot-Corp/vscode-extension-ai/commit/3d4fa2e540dbb3ce9203ec1d46578eaabfd1db00))
- add context preview ([54e207e](https://github.com/Bezot-Corp/vscode-extension-ai/commit/54e207e6b3911f337371a740439b548d7ccec0db))
- add open files context controls ([881656b](https://github.com/Bezot-Corp/vscode-extension-ai/commit/881656b9a3b799fee178222363c856ea9c60a84e))
- add provider and context modes ([6e122d1](https://github.com/Bezot-Corp/vscode-extension-ai/commit/6e122d110f5f37653fcc3538669f5c3d0a00a982))
- add streaming chat responses ([3a1f003](https://github.com/Bezot-Corp/vscode-extension-ai/commit/3a1f003f328b336686ab2ae6c5418ca6d1afaffd))

# 1.0.0 (2026-06-06)

### chore

- require VS Code 1.120 ([a943e3b](https://github.com/Bezot-Corp/vscode-extension-ai/commit/a943e3b9726872d6f69e5f1887cf437d284fec82))

### Features

- create extension to vscode ([6ee6943](https://github.com/Bezot-Corp/vscode-extension-ai/commit/6ee6943f014fa3ab1917cc52e9fa5de35aff9e31))

### BREAKING CHANGES

- VS Code 1.120 or newer is now required.
