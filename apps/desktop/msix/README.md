# DropArc for the Microsoft Store (MSIX)

DropArc is an update of the product that is already in the Store as "Fluxo File Converter" (9P1T49TV1MCH). Don't create a new product: updating keeps the link, the reviews and the people who installed it.

`identity.json` holds the values from Partner Center > Product identity. The package name `Fluxo.FluxoFileConverter` can never change, and nobody sees it.

## Rename and update

1. Partner Center > **Fluxo File Converter** > **Product management** > **Manage app names**: reserve **DropArc**. The name in the package must be reserved first, or the upload is refused.
2. From `apps\desktop` run `.\msix\build-msix.ps1`. It creates `DropArc_<version>_x64.msix`.
3. Start an update of the product. On **Packages**, add the new file and remove the old one.
4. On **Store listing**, choose DropArc as the product name. The text and pictures to use are in `store/listing.md`.
5. Submit. When it is live, the old name can be removed under **Manage app names**.

The Store refuses versions that start with 0. Every later update needs a higher `version` in `src-tauri/tauri.conf.json` (and Cargo.toml / package.json).

The publisher shows as "Fluxo" because that is the name of the developer account. If it changes there, change `publisherDisplayName` too: they must match.

Optional local test before you submit (Windows Developer Mode on):
`Add-AppxPackage -Register .\msix\staging\AppxManifest.xml`
