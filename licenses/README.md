# Third-party notices

Third-party code and fonts retain their own licenses. When building the
desktop app, `node scripts/third-party-notices.mjs` generates
`THIRD-PARTY.txt` from the installed production npm packages and the locked
Cargo graph. The inventory includes build tools and platform-specific crates
that may be absent from an individual binary. Source links point to the
versions used, including the unmodified MPL components.

Run `npm ci` first. Review new dependencies and bundled native libraries
before distributing a release. Tauri includes this directory, the software
license, the branding policy and both font licenses in the application.
Gitilla invokes the user's Git executable separately.

Some published crates omit upstream license files. The following supplemental
texts come from the repositories at the revisions recorded by Cargo:

- [alloc-stdlib](https://github.com/dropbox/rust-alloc-no-stdlib/tree/0a81fd6928ea3b33c8cd484aa4575d50ffb98012)
- [dlopen2 and dlopen2_derive](https://github.com/OpenByteDev/dlopen2/tree/cc80e4a0a90d499b677fdf7743699b4b3a43a989)
- [objc2 family and SDK notes](https://github.com/madsmtm/objc2/tree/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df)
- [webview2-com family](https://github.com/wravery/webview2-rs/tree/edc2caf886175ccaebe86078c9cfe1ae2a187328)
