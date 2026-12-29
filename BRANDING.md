# Gitilla branding and redistribution

The Apache License 2.0 covers Gitilla’s original software and documentation.
It does not grant permission to use Gitilla as the name or identity of your
own product. Section 6 allows customary references to the project's origin.
You may describe a fork as “based on Gitilla” and retain required notices.

## Official packages

You may mirror or redistribute a complete, unmodified installer, archive or
update published by Gitilla with its original name and artwork. Package
managers may fetch and install these files unchanged. Compare the artifact
with the published SHA256SUMS.txt for that release. This permission does
not imply endorsement of a mirror or distributor.

## Modified or independently built distributions

Unless you have separate permission, use a distinct name and artwork for
public distributions of modified, rebuilt or repackaged versions. This
includes builds from unchanged sources. To prepare your distribution:

1. Set your product name and unique identifier in `src-tauri/tauri.conf.json`.
   Use your own updater endpoint and signing key, or disable updates.
2. Replace the app icons in `src-tauri/icons/` and the favicon in
   `public/gitilla.svg`. Check window titles, menu labels, localized strings,
   desktop entries, installer names and links for your product identity.
3. Replace reserved artwork in any documentation or website you redistribute.
   Keep the software license and applicable attribution notices.

## Reserved assets

The following original artwork and promotional materials are excluded from
the Apache grant. All rights are reserved by their respective owners except
as permitted here, by a separate license or by applicable law.

- Gitilla logos in `public/gitilla.svg` and `website/assets/gitilla.svg`
- Product icons in `src-tauri/icons/`
- Promotional image `website/assets/og-image.png`, screenshots in
  `website/assets/screenshots/` and media in `website/assets/video/`

You may copy and display these assets as part of local development, testing
and contributions to Gitilla, including source forks used for collaboration.
This policy does not change rights previously granted, restrict the Apache
license on the code, or cover third-party marks and fonts.
