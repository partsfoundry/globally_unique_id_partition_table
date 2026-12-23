# Fuzz targets of `globally_unique_id_partition_table`

The targets use cargo-fuzz and need a nightly toolchain. From the repository root:

```sh
rustup toolchain install nightly --profile minimal
cargo install --locked cargo-fuzz
cargo +nightly fuzz list
cargo +nightly fuzz build
```

The weekly workflow runs every target for five minutes. To run one by hand, give libFuzzer a
scratch directory first, so that what it finds does not land among the committed inputs:

```sh
mkdir -p "${TMPDIR:-/tmp}/work"
cargo +nightly fuzz run <target> "${TMPDIR:-/tmp}/work" fuzz/seeds/<target> -- -max_total_time=300
```

Each `fuzz/seeds/<target>` directory holds the inputs a run starts from. A crash input is not
committed: it becomes a regression test in the crate, beside the code it broke.

`fuzz/seeds/globally_unique_id_partition_table` also holds copies of the inputs in `tests/fixtures`.

## `globally_unique_id_partition_table`

Every partition table comes from a disk somebody else formatted, with somebody else's tool,
possibly years ago and possibly on purpose. Every field the parser trusts is one an attacker with a disk
image gets to choose.

The crate's mutation tests flip one byte of a valid table at a time. Their three live exhaustive
sweeps make 539,136 validations: 130,560 single-byte corruptions of a real header, 261,120 of a
small four-entry table, and 147,456 single-bit and complemented flips of the real 16 KiB array. A
4,177,920-case full-byte sweep of that array stays under `#[ignore]`.

Its 17 Kani harnesses cover whole domains: all 2^1024 entries, all 2^128 on-disk identifiers, every
value of all nine header fields, and the bounded shape `parse` is total on. Both approaches leave
one space open. The interesting arithmetic needs several hostile fields at once: `entry_count *
entry_size_bytes`, `alternate_logical_block_address - entry_array_blocks()`, and
`last_usable_logical_block_address > block_count - backup_reserved`, where `backup_reserved` is
the local variable in `src/table.rs` that counts the blocks the backup array and header occupy. A
single-byte mutation cannot reach it, because changing any field breaks the cyclic redundancy
check (CRC), and proving that the CRC catches it is the mutation test's job. The fuzzer explores
arbitrary tables that also pass the CRC, which neither of the other two covers.
What it looks for is a table that survives the CRC and then makes that arithmetic wrap.

The fixtures use 512-byte blocks. 4K-native disks exist, and the parser takes the block size from
the header block's length, so a second split would be worth adding.
