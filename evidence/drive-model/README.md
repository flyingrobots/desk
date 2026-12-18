# WARP Drive acceptance model

Run `python3 -B drive_model.py` from this directory. The model uses the Python standard library, Linux, a C library exposing `renameat2`, and a temporary filesystem supporting `RENAME_NOREPLACE` and directory sync. Unsupported environments may fail. The script takes no input paths. It creates private temporary directories and cleans them up. Compare stdout with `results.txt`.

## What the six tests establish

- The fixture imports A, edits the original to B, forks A and edits the fork to C. Approval pins C even when the project advances. A repeat returns the receipt. Changing the target under that request ID fails. After fixture removal, replay reconstructs A, C, ancestry, B’s observed digest and the receipt with zero audited file calls. B’s bytes stay on disk during the exercise.
- An adapter child exits immediately after publishing C. The mock ledger retains only the release. Both a matching destination and a later missing destination leave `OutcomeUnknown` in place. Repeated submission never republishes.
- Empty, BOM with CRLF, multibyte and 64,000-byte inputs survive unchanged. Invalid UTF-8, 64,001 bytes and a changed preview leave the mock project empty.
- Existing bytes and file identity survive a collision even for identical content.
- Two workers stage competing revisions behind a barrier. One atomic publication wins. The other returns `DestinationOccupied`.
- Revoking a staged request prevents release and removes the temporary file.

## Scope

This is a Linux example for Desk RFC 0015. The ledger, grant checks, file references and project edits are in memory. The fixture exercises real file I/O, a real child process exit and a pure replay function. The replay counter covers Python audit events for `open` and `os.*` while the function runs.

Production work still includes Desk, Ambyte and Echo integration, authenticated witnesses, durable host restart, complete crash coverage, grant and path security, disclosure controls, history budgets, and platform-specific durability checks. Passing this model confers no permission to enable transfers.
