# Mnemos for Linux x86-64

This developer preview includes the desktop in Lightweight mode, the command line, an optional local model client, a stdio MCP server and an unpacked browser extension with its native host. No service starts on installation. Use fictional data while evaluating this preview.

## Try it without installing

After verifying the archive digest against a trusted copy, extract it into a new private directory. Open a terminal there and run `./bin/mnemos-desktop`. The desktop needs GTK 3, WebKitGTK 4.1 and compatible system libraries. If the program fails to load a shared library, [build from source](../../docs/INSTALL.md) on your system. Never substitute a library with a different major version.

Select **New vault** and a fresh location for testing. Keep the passphrase separately. Create a project, press **Ctrl+I** and import the included `examples/madar.json` as JSON. Search for `SQLite` or `الخريطة`. In **Backups**, save an encrypted snapshot. Lock the vault, restore the snapshot to another new location and choose **Verify**. [Desktop guide](../../docs/desktop/README.md)

To try account migration, choose **Import file** and **Timestamped chat**, then select `examples/field-notes.txt`. Open the result and check both speakers. Search for `contour` as the vault owner. The imported chat is marked sensitive and excluded from prepared context. This option reads a formatted text copy that you select. It has no access to your account.

## Install for this login

Read the included **INSTALL.md** before running `./install.sh --desktop-entry`. To install only the CLI, run `./install.sh --cli-only`. Neither option needs administrator rights. Keep personal files and vaults outside this directory. Exit Mnemos and run the matching `./uninstall.sh` to remove the installation. Removing Mnemos leaves vaults, snapshots, personal settings and separately registered integrations in place.

## Privacy

Do not paste passwords, signing keys or private tokens into a project. Keep personal and professional material in separate vaults. Choosing a different vault in the desktop does not switch the browser host away from the default vault. Review the exact text and destination before copying. Read **PRIVACY.md** and **SECURITY.md** for the remaining limitations. Optional integrations require separate activation. No model is included.

## Automatic memory preview

The optional service and browser builds include scoped automatic capture and context delivery. Follow the [automation setup](../../docs/automation/README.md) to start the locked service, register its browser bridge and explicitly enable accounts. No site is observed until setup consent. This is an experimental milestone with synthetic provider coverage. Read its [verification record](../../docs/automation/VERIFICATION.md) before using a real account.

## Read offline

[Imports](../../docs/importers/README.md) · [Handoffs](../../docs/CONTEXT.md) · [Client permissions](../../docs/PERMISSIONS.md) · [Backup and recovery](../../docs/portable/README.md) · [Browser](../../docs/extension/README.md) · [Known limits](../../docs/KNOWN_ISSUES.md)

Keep this extracted folder for the guides and examples. The installer only copies the programs, selected resources, license notices and uninstaller. References to source files use paths within the matching source archive.
