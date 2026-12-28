# DropArc for the Microsoft Store (MSIX)

1. In Partner Center create a product of type **MSIX or PWA app** and reserve the name.
2. Open the product, go to **Product management > Product identity**, and copy the three values into `identity.json`.
3. From `apps\desktop` run `.\msix\build-msix.ps1`. It builds the app and creates `DropArc_<version>_x64.msix`.
4. Upload that file on the submission's Packages page. The Store signs it.

Updating later: raise `version` in `src-tauri/tauri.conf.json` (and Cargo.toml / package.json), run the script again, and upload the new file in a new submission.

Optional local test before you submit (Windows Developer Mode on):
`Add-AppxPackage -Register .\msix\staging\AppxManifest.xml`
