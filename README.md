# globally_unique_id_partition_table

[![check](https://github.com/partsfoundry/globally_unique_id_partition_table/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/partsfoundry/globally_unique_id_partition_table/actions/workflows/ci.yml?query=branch%3Amain)
[![proofs](https://github.com/partsfoundry/globally_unique_id_partition_table/actions/workflows/proofs.yml/badge.svg?branch=main)](https://github.com/partsfoundry/globally_unique_id_partition_table/actions/workflows/proofs.yml?query=branch%3Amain)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](https://github.com/partsfoundry/globally_unique_id_partition_table#license)
[![minimum Rust version](https://img.shields.io/badge/rust-1.89%2B-blue.svg)](https://github.com/partsfoundry/globally_unique_id_partition_table/blob/main/Cargo.toml)

The globally unique ID (GUID) partition table of the Unified Extensible Firmware
Interface (UEFI) 2.10, section 5.3, the GPT (Guid
Partition Table): reading one, writing one, and refusing a bad one. The three letters "GPT" are the
UEFI disk format and have nothing to do with language models. `no_std`, no allocation, no `unsafe`,
no I/O of any kind. Every function takes bytes the caller already read and returns bytes the caller
is about to place, so the tests run on the host against disks that real tools made. Its
dependencies are `uuid` (default features off) and `master_boot_record`, which writes and checks the
protective master boot record (MBR). The reasons behind the design, the arithmetic that is easy to
get wrong and what the crate deliberately leaves out are in [docs/design.md](docs/design.md).

## The contract

- `PartitionTable::parse(header_block, entry_array)` judges the table against
  the disk: the header (`Header::decode`: signature, revision, size, both reserved regions, its own
  cyclic redundancy check (CRC)), the array CRC, the usable range, partitions off the end and
  partitions that overlap.
  `parse` takes the disk's size from the header and never sees the device, so a caller runs three more
  checks after it: `check_disk_size` against the device, `check_backup` against the last block, and
  `check_protective_master_boot_record` against block 0. `check_backup` compares the backup copy field by field.
  `parse_backup` opens a disk with a damaged primary from its last block alone, and returns a
  table normalized to the primary's orientation, so `write_primary_header` and `entry_array`
  restore the primary. `create` builds a table, and
  `write_protective_master_boot_record`, `write_primary_header` and `write_backup_header` lay it out. `master_boot_record::validate`
  refuses a hybrid MBR on purpose (one disk described twice by tools that will
  not agree for long).
- `Entry::decode` judges nothing: every one of 2^1024 bit patterns is an entry, so the round trip
  is provable over all of them. Only an all-zero type GUID makes an entry unused.
- A GUID uses mixed-endian order on disk: the first three groups are little-endian integers and the last two
  are bytes in the order written. `guid::from_disk` and `guid::to_disk` are the only functions that
  see on-disk bytes, so a `Uuid` here is always in the order of Request for Comments 9562.
- `last_logical_block_address` is inclusive. A one-block partition has `first_logical_block_address == last_logical_block_address`.
- The crate computes `entry_count * entry_size_bytes` from a hostile header without overflow and returns an
  error, never a shortened CRC.
- `span::Span::covering` turns a byte range into whole transfers.
- `guid::types` names the well-known type GUIDs. A system's own private types belong to that system
  and are not listed; `guid::types::name` answers `None` for one it does not know, so a tool prints
  the raw GUID.
- What the two real fixtures taught: macOS writes no GPT partition names (72 zero bytes where the
  name goes), so nothing built on this crate may key off the name; identify a partition by type GUID
  or unique GUID. The two tools write different cylinder-head-sector (CHS) bytes in the protective
  MBR and both are right, so `master_boot_record::validate` checks only the fields that protect (start at logical
  block address (LBA) 1, cover the disk).

## EXAMPLES

```rust
use globally_unique_id_partition_table::PartitionTable;
use globally_unique_id_partition_table::testing::sample_disk;

// A 64 MiB disk with 512-byte blocks and one partition; only its first 34 blocks are real.
let disk = sample_disk();
// The array is not always at block 2: decode the header first and read `entry_array_logical_block_address`. Here
// the sample disk puts it at block 2.
let table = PartitionTable::parse(&disk[512..1024], &disk[1024..1024 + 16384])?;
for (index, partition) in table.partitions() {
    println!("{}: {} blocks", index + 1, partition.blocks()?);
}
# Ok::<(), Box<dyn core::error::Error>>(())
```

The line that begins `# Ok` is a rustdoc doc-test line: rustdoc hides it in the rendered page and
uses it to compile the example. To copy the block into a program, put it in a `main` that returns
`Result<(), Box<dyn core::error::Error>>` and delete the `# ` that begins that line.

After `parse`, a caller runs the three checks the contract names: `check_disk_size` against the
device, `check_backup` against the last block, and `check_protective_master_boot_record` against
block 0. To find the array on a disk whose array is not at block 2, call `Header::decode` on block 1
before `parse` and read `entry_array_logical_block_address`. `PartitionTable::create` builds a
table, and its documentation comment in `src/table.rs` has a complete example of the write functions.

## What is proven

Seventeen Kani harnesses, in `src/verification.rs`, each with a falsification patch in
`falsifications/` named `<module>.<harness>.patch`:

- `crc32_matches_its_bitwise_definition` and `a_single_byte_change_always_changes_the_crc`
- `an_entry_survives_the_round_trip` and `a_guid_survives_the_on_disk_layout`
- `a_headers_fields_survive_the_round_trip` and `the_header_fields_partition_the_block`
- `overlap_is_exactly_sharing_a_block` and `an_entries_block_count_never_panics_and_is_exact`
- `create_never_lays_out_a_table_parse_would_reject` and
  `a_backup_header_restores_the_table_it_was_written_from`
- `the_header_checks_before_the_crc_are_total` and
  `the_header_crc_in_pieces_is_the_crc_of_the_whole`, the two stages of `Header::decode`
- `a_span_always_contains_what_was_asked_for` and `a_name_always_decodes_into_its_documented_buffer`
- `the_entry_array_check_is_total`, `the_table_checks_are_total_on_one_entry` and
  `the_partition_checks_are_total_on_one_entry`, which with the two `Header::decode` stages make
  `parse` total on a 512-byte block and a one-entry array. The CRC harnesses bound their inputs:
  `crc32_matches_its_bitwise_definition` covers 8-byte inputs and
  `the_header_crc_in_pieces_is_the_crc_of_the_whole` covers 2-byte inputs cut into pieces, while
  `crc32` runs over any length. On a 512-byte block, `Header::decode` covers 92 to 512 bytes; a
  larger block, up to the 4096-byte maximum, lets the header reach 4096 bytes. The totality argument
  for those longer inputs rests on inspection rather than on Kani.
  `the_header_checks_before_the_crc_are_total` takes the first 92 bytes of the 512-byte block as
  symbolic and leaves the other 420 bytes zero. Two of the three `parse` harnesses
  replace a function with a stand-in that returns any answer the real one can give, which needs
  Kani's stubbing feature, and the manifest's `[package.metadata.kani]` table turns that on

Where a domain is small enough to count, the tests count it: every single-byte corruption of a real
header block and of a small table. The commands that run the proofs, and what a passing run prints,
are under Running the proofs below.

## What is on the disk

```text
  LBA 0     protective MBR   one fake record of type 0xEE covering the whole disk
  LBA 1     primary header   92 bytes: signature, geometry, two CRC-32s, the disk GUID
  LBA 2..   entry array      128 entries x 128 bytes = 16 KiB
  ...       the partitions, between first_usable_logical_block_address and last_usable_logical_block_address
  LBA n-33  backup array     the same 16 KiB again
  LBA n-1   backup header    the same header, my_logical_block_address and alternate_logical_block_address swapped
```

Four CRC-32s (a header CRC and an array CRC, each stored twice) let a GPT detect damage, so every
check here returns an error and never a warning.

## Building and testing

Install Rust with `rustup` from <https://rustup.rs>. The host tests also need a C toolchain and
linker; on Debian and Ubuntu, `apt-get install build-essential` provides them.

```sh
cargo build
cargo test            # every host test; the manifest compiles this package's tests optimized in dev
cargo test --release  # the same host tests in a release build
rustup target add aarch64-unknown-none-softfloat riscv64imac-unknown-none-elf x86_64-unknown-none
cargo build --lib --target aarch64-unknown-none-softfloat
cargo build --lib --target riscv64imac-unknown-none-elf
cargo build --lib --target x86_64-unknown-none
```

Run `rustup target add` once, before the first bare-metal build. Those three are the targets
`ci.yml` builds, and no test target needs a feature.

`cargo test` runs the three live corruption sweeps in every profile. One sweep,
`every_single_byte_corruption_of_the_entry_array_is_caught`, carries `#[ignore]`; run it with
`cargo test --release -- --ignored`, which took 188 seconds on an 80-core Linux host.

### Depending on the crate

The crate stays unpublished (`publish = false`), and neither crates.io nor docs.rs carries it. Its
`master_boot_record` dependency also comes from GitHub, so a consumer needs network access to
GitHub. The repository holds two packages, `fuzz` and `globally_unique_id_partition_table`, so
name the package when adding it:

```sh
cargo add --git https://github.com/partsfoundry/globally_unique_id_partition_table globally_unique_id_partition_table
```

Or write the dependency directly:

```toml
[dependencies]
globally_unique_id_partition_table = { git = "https://github.com/partsfoundry/globally_unique_id_partition_table" }
```

`cargo doc --no-deps` builds the crate's API documentation.

The fuzz target needs cargo-fuzz and a nightly toolchain, and [fuzz/README.md](fuzz/README.md) says
more about it:

```sh
rustup toolchain install nightly --profile minimal
cargo install --locked cargo-fuzz
cargo +nightly fuzz build
mkdir -p "${TMPDIR:-/tmp}/work"
cargo +nightly fuzz run globally_unique_id_partition_table "${TMPDIR:-/tmp}/work" fuzz/seeds/globally_unique_id_partition_table -- -max_total_time=300
```

libFuzzer writes what it finds into its first corpus directory, so the writable one comes first and
the committed seeds second. `-max_total_time=300` stops the run after five minutes, as the weekly
workflow does.

### Running the proofs

Install Kani first, which `rustup` does not carry: `cargo install --locked kani-verifier --version
0.68.0`, then `cargo kani setup`. The setup step downloads a model checker, so it needs network
access. CI uses 0.68.0, and another version may verify differently.

A full `cargo kani` run takes 5 minutes 26 seconds in the crate's `proofs` CI run on a
GitHub-hosted x86_64 runner. On an 80-core x86_64 Linux host it took 616 seconds, with
`a_name_always_decodes_into_its_documented_buffer` alone taking 164 seconds; expect the CI figure
to be about half the time on a developer host. It peaks at 1686 MiB on an x86_64 Linux host. One
harness runs on its own, with the full path, because `--exact` refuses a bare name:
`cargo kani --harness verification::the_entry_array_check_is_total --exact`. `src/verification.rs`
holds 17 harnesses, each with a patch in `falsifications/`.

A passing run prints lines that look alarming and mean nothing: `use of an unstable feature`,
`Found the following unsupported constructs`, `aborting path on assume(false)`, checks described as
unreachable code, and the future-compatibility warnings Kani's toolchain raises. The answer is the
last line: `Complete - 17 successfully verified harnesses, 0 failures, 17 total.`

### Running one falsification patch

```sh
patch -p1 --no-backup-if-mismatch < falsifications/verification.overlap_is_exactly_sharing_a_block.patch
cargo kani --harness verification::overlap_is_exactly_sharing_a_block --exact   # prints VERIFICATION:- FAILED
patch -R -p1 --no-backup-if-mismatch < falsifications/verification.overlap_is_exactly_sharing_a_block.patch
```

That patch weakens `Entry::overlaps` so that a partition meeting the next one in a single block
reads as disjoint, and the harness then fails its own `assert_eq!(a.overlaps(&b), shared)`. The run
prints `VERIFICATION:- FAILED` at that harness and ends with
`Complete - 0 successfully verified harnesses, 1 failures, 1 total.`

Kani prints a placeholder message at the failed assertion, `This is a placeholder message; Kani
doesn't support message formatted at runtime`, pointing into `core/src/panicking.rs`. The run shows
it twice: once for `assert_eq!(a.overlaps(&b), shared)` and once for the symmetry assertion after
it. The reverse `patch -R -p1` line restores only the files that patch touched, so unrelated edits
under `src` survive; `git checkout -- src` would discard them.

A patch is recorded rather than typed. Each hunk's `Region:` line, in the prose head before the
diff, names the item the weakening lives in and the SHA-256 digest of the text it replaces. The
check holds the hunk to that text rather than to a line number, so it accepts a hunk that moved
whole and refuses one whose text changed. The shared scaffold,
[partsfoundry/crate-workflows](https://github.com/partsfoundry/crate-workflows), holds the Python
script `falsify.py` in its `helpers` folder. Run that script from this crate's root, by its path in
a checkout of that repository: `falsify.py --record <module>::<harness>` writes a patch, and the
`patch -p1` line above replays one.

## Regenerating the fixtures

Each fixture in `tests/fixtures/` is the first 34 and last 33 blocks of a 64 MiB image with
512-byte blocks: the whole primary table and the whole backup table, without the space between.

```sh
# sgdisk (gptfdisk)
dd if=/dev/zero of=gpt64.img bs=1M count=64
sgdisk -n 1:2048:+4M  -t 1:EF00 -c 1:"EFI system"   gpt64.img
sgdisk -n 2:0:+10M    -t 2:8300 -c 2:"linux root"   gpt64.img
sgdisk -n 3:0:0 -t 3:EC5CC08B-D749-4434-AC38-A274C50385BA -c 3:"cricker data" gpt64.img
sgdisk -U 1A2B3C4D-5E6F-4718-9A0B-C1D2E3F40506 gpt64.img
sgdisk -u 1:11111111-2222-4333-8444-555555555501 \
       -u 2:11111111-2222-4333-8444-555555555502 \
       -u 3:11111111-2222-4333-8444-555555555503 gpt64.img
dd if=gpt64.img of=sgdisk-64m.head bs=512 count=34
dd if=gpt64.img of=sgdisk-64m.tail bs=512 skip=131039 count=33

# macOS, no root needed for a disk image
dd if=/dev/zero of=apple64.img bs=1m count=64
hdiutil attach -nomount -imagekey diskimage-class=CRawDiskImage apple64.img   # prints /dev/diskN
diskutil partitionDisk /dev/diskN GPT MS-DOS ESP 16M HFS+ MACDATA 0b
hdiutil detach /dev/diskN
dd if=apple64.img of=apple-64m.head bs=512 count=34
dd if=apple64.img of=apple-64m.tail bs=512 skip=131039 count=33
```

On Debian and Ubuntu, the `gdisk` package provides `sgdisk`. Some Linux versions of `dd` reject
`bs=1m`, so the sgdisk block uses `bs=1M`; the macOS block keeps `bs=1m`.

The third partition's label, `cricker data`, is arbitrary; it stays because the type GUID and not
the label identifies the partition.

## BUGS

- A header that declares more than 92 bytes is re-emitted as 92 by `write_primary_header`.
- The reader checks the header's reserved tail and tolerates a non-zero entry tail and non-zero
  reserved attribute bits: the header tail protects the CRC's meaning, and nothing this crate reads
  depends on the others.
- `uuid` is re-exported as `globally_unique_id_partition_table::uuid`, so a caller names the
  type this crate returns without a second manifest line at a matching major.
- Block addresses are bare `u64` values and block sizes are bare `usize` values for 0.1.0, as
  `gpt` and `gptman` use; `gpt_disk_types` and `hadris-part` wrap them in newtypes that catch a
  swapped pair at compile time. The bare values are revisited at 1.0.

## Minimum Rust version

Rust 1.89 (the `uuid` dependency requires it). To check it:

```sh
rustup toolchain install 1.89 --profile minimal
rustup target add --toolchain 1.89 x86_64-unknown-none
cargo +1.89 test
cargo +1.89 build --lib --target x86_64-unknown-none
```

## License

Licensed under either of MIT (LICENSE-MIT) or Apache-2.0 (LICENSE-APACHE), at your option.
