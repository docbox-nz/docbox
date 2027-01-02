# Docbox Factories

This crate depends on and exposes the factory dependencies, configs, and construction functions for all the supported backends.

This allows crates like `docbox-core` and `docbox-database` to consume just the interface crates like `docbox-secrets` and `docbox-storage` while being ignorant to the underlying implementation provided that it follows the interface.

This allows the underlying implementations to be updated without forcing an update to every crate which uses their interface

i.e without this crate updating the database search backend requires releasing a new version of every crate that depends on search.

This way only direct consumers of this crate need to update when the underlying factories update.
