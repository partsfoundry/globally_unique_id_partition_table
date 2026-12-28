# Changelog

Dates are UTC. One line per release, what changed and why, so a reader of the diff has the
sentence beside it.

## 0.1.0-pre.2

- `master_boot_record` moves from a commit pin to its release tag `v0.1.0-pre.1`. A caller that
  pins it by `rev` must name the same `tag`, because Cargo reads the two as different sources and
  builds two copies of the crate.
- Before the first publish: `Header`, `Entry` and `Span` fields are private behind accessors.
  `Span::covering`, `Span::buffer_size_bytes`, `Entry::blocks`, `Entry::with_name`,
  `Entry::name_utf8` and `PartitionTable::check_disk_size` return `Result` with `SpanError`,
  `EntryRangeError`, `EntryNameError`, `EntryNameBufferError` and `DiskSizeError`. `Error` causes
  are split, and every named-field variant is `#[non_exhaustive]`. `BackupMismatchError` and
  `MasterBootRecordError` are chained through `source`. `PartitionTable::block_size_bytes`
  becomes `logical_block_size_bytes`, and `BackupMismatch` becomes `BackupMismatchError`. The
  five table methods that take a block now refuse one whose length is not the table's logical
  block size, with `BlockSizeMismatch`. `Span::buffer_size_bytes` refuses a transfer size of
  zero. The names round applies the other ratified names. The D6 newtypes
  `LogicalBlockAddress`, `BlockSize`, `ByteOffset` and `ByteLength` have `new` and the accessors
  `get`, `size_bytes`, `offset_bytes` and `length_bytes`.

## 0.1.0-pre.1

- First version.

## BUGS

- The template's lag check guards the CI pin, not this file; a change that matters to a user of
  the crate belongs in a release line here.
