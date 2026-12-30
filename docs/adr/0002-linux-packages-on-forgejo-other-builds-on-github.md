# Linux packages go to Forgejo, Windows and macOS builds to GitHub

The source lives on GitHub, and GitHub Actions builds every platform, because Forgejo would need our own Windows and macOS machines. Arch and Debian packages are then uploaded to the package registry of `repos.bangmarcel.art` (Forgejo 17), so Linux users install and update with `pacman` and `apt`. Forgejo signs both repositories itself, so we hold no signing key. Windows and macOS have no such registry, so their downloads are on the GitHub release.

## Consequences

One release ends up in two places, and either upload can fail alone. The publish step must therefore be safe to run again for the same version.
