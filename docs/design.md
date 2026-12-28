# The crate's design

`globally_unique_id_partition_table` holds the globally unique ID (GUID) partition table, the GPT
(Guid Partition Table) of the Unified Extensible Firmware Interface (UEFI) 2.10, section 5.3, as
pure computation: parse a table from bytes, validate it, build one, and lay one out. The [README](../README.md) states the
contract, an example, the commands that build, test and prove the crate, and the recipe that
regenerates the fixtures. This note gives the reasons behind the design: why the crate does no I/O,
what the layering buys, the three pieces of arithmetic that are easy to get wrong, what two
independent writers taught the tests, what the crate counts and what it proves, why each module
exists, and what the crate deliberately leaves out.

A GPT carries four cyclic redundancy check (CRC) values: a header CRC and an array CRC, each stored
twice. That lets a GPT tell a reader it found damage, which most on-disk structures cannot, and it is
one reason every check here returns an error and never a warning. A table that half-validates is a
table somebody is about to write a filesystem onto.

## Pure computation, and the layering the proofs need

No function here reads or writes a block device. Each one takes bytes the caller already read and
returns bytes the caller is about to place. The payoff is not tidiness: the crate compiles for the
host, so its tests run in milliseconds against tables that real tools wrote, with no emulator and no
disk in the loop. The crate is `#![no_std]`, allocates nothing, allows no `unsafe`, and takes the
entry array as a caller-supplied buffer, so a kernel can hand it a stack array.

The layering is what makes the proofs possible, so it is worth stating as a table:

| function | judges | can fail |
|---|---|---|
| `Entry::decode` | nothing | no: all 2^1024 bit patterns are entries |
| `Header::decode_fields` | nothing | no: nine fields at nine offsets |
| `Header::decode` | one block on its own terms | signature, revision, size, both reserved regions, its own CRC |
| `PartitionTable::parse` | the table against the disk | array CRC, usable range, partitions off the end, partitions that overlap |
| `PartitionTable::check_backup` | the two copies against each other | nine fields, by name |
| `master_boot_record::validate` | the block at logical block address (LBA) 0 | signature, the protective master boot record (MBR), hybrid MBRs |

`Entry::decode` judging nothing is the trick the whole design rests on. A decoder that judges
nothing is total by construction, so its round trip holds for every input there is, and every rule
sits in one place rather than scattered through the decoder.

## Three things that are easy to get wrong

### A GUID is mixed-endian, and only partly

Everybody writes `C12A7328-F81F-11D2-BA4B-00A0C93EC93B`. The five groups do not share a byte order.
The first three are integers and go on disk little-endian; the last two are byte strings and go in
the order written:

```text
  28 73 2A C1  1F F8  D2 11  BA 4B  00 A0 C9 3E C9 3B
  \--------/   \---/  \---/  \---/  \-----------------/
   u32 LE      u16 LE u16 LE       as written
```

The layout is Microsoft's `GUID` struct, which UEFI inherits. Get it wrong and you have an
identifier that looks entirely reasonable, matches nothing, and sits byte-reversed in three groups
out of five. The crate's identifier type is `uuid::Uuid`, always in Request for Comments 9562
order; `guid::from_disk` and `guid::to_disk` are the only functions that see on-disk bytes.

A version-4 identifier meets the same rule from the other side. Its version nibble is the top of
the third group, which lands in on-disk byte 7, and its variant bits are the top of the fourth
group, on-disk byte 8. Setting them at the wrong offsets still produces an identifier that is
unique and unpredictable and that every tool reads as some other version, forever. No round-trip
test catches that, so the test asserts on the on-disk bytes at those two positions.

### `last_logical_block_address` is inclusive

A one-block partition has `first_logical_block_address == last_logical_block_address`. Two
partitions where one ends on the block the next begins on overlap, and two filesystems then fight
over one sector forever. Half-open thinking gives you an off-by-one that a casual test misses,
because real tools write 2048-aligned tables with gaps between the partitions.

### The entry array's size is one `u32` times another

`entry_count * entry_size_bytes` taken from a hostile header overflows `usize` on a 32-bit target.
`Header::entry_array_size_bytes` multiplies in `u64` and returns `None` when the product does not
fit `usize`, and `check_entry_array` turns that into `Error::EntryCountOverflow`. Saturation would be
worse than an error: it would CRC a shorter buffer than the header claims and then declare the
table good.

## What the fixtures taught

The tests run against two tables this crate did not write, from implementations that share no code:
`sgdisk` 1.0.10 (gptfdisk, C++) and macOS `diskutil`. Both live in `tests/fixtures/` as the first 34
and last 33 blocks of a 64 MiB image, about 34 KiB each, and the [README](../README.md) carries the
commands that regenerate them.

A parser that only round-trips its own output proves nothing, because it makes every mistake
symmetrically on the way in and on the way out. Two independent writers bought three things:

- **macOS writes no GPT partition names.** The image came from
  `diskutil partitionDisk ... MS-DOS ESP 16M HFS+ MACDATA 0b`; that command names both volumes,
  and both GPT entries hold 72 bytes of zero where the name goes. On a Mac the volume name lives in the
  filesystem and nothing asks the partition table. `sgdisk` and Linux tools do write the name. The
  consequence is a design constraint on anything built on this crate: a partition browser cannot
  key off the GPT name, because on any disk a Mac touched there is not one. Identify a partition by
  its type GUID, or by its unique GUID for one particular partition.
- **The two tools write different cylinder-head-sector (CHS) bytes and both are right.** `sgdisk`
  computes the real cylinder, head and sector of the last block (`28 20 08`); macOS writes
  `FE FF FF`, the "out of range, use the address" marker. Nothing has read a CHS field in thirty
  years. A validator written from one tool's output would have rejected the other's disk outright,
  so `master_boot_record::validate` checks the two fields that do the protecting (start at block 1,
  cover the disk) and ignores CHS.
- Both write 128 entries of 128 bytes, with identical geometry, arrived at independently. The
  specification does not require either number; it is simply what both do.

Re-emitting `sgdisk`'s table reproduces its bytes exactly, and *rebuilding* it from its parsed
description with `PartitionTable::create` reproduces its bytes exactly too. That is the strongest
statement available about the writer: not "our writer agrees with our reader" but "our writer
agrees with gptfdisk".

## Hybrid MBRs are refused, deliberately

A hybrid MBR puts real partition records beside the protective one, so that a GPT-unaware system can
boot from them. The format's worst failure mode comes along with it: one disk described twice, by
two tools that will not agree for long. `master_boot_record::validate` returns
`MasterBootRecordError::DuplicateRecord`, so a message can say what it found rather than "invalid
MBR". Relaxing this is a decision a later release can make with the error already named.

## Counting what can be counted

Where a domain is small enough to enumerate, the tests enumerate it. Each sweep is complete for its
table: not a sample, not a bound.

| what | cases |
|---|---|
| every single-byte corruption of a real header block | 130,560 |
| every single-bit corruption of the real 16 KiB entry array, plus every byte complemented | 147,456 |
| every single-byte corruption of a small four-entry table, header and array both | 261,120 |
| every single-byte corruption of the real entry array | 4,177,920 |

The crate keeps the last sweep, marked `#[ignore]`, because 4.18 million CRCs over 16 KiB apiece is
68 gigabytes of polynomial. It ran and it passes; the bit-flip sweep is what the gate runs, and the
ignored one runs on demand after any change to the CRC or to the array handling. The Miri run
skips the three live sweeps: an interpreter runs that polynomial about a thousand times slower than
silicon, the header sweep alone would take most of a day, and Miri judges memory rules rather than
CRC completeness, while the clean-fixture tests still walk every path the sweeps walk. To run it,
install the nightly toolchain with its Miri component
(`rustup toolchain install nightly --profile minimal --component miri`), then run
`cargo +nightly miri test`.

The 163 seconds the full sweep takes is a measurement worth recording. A byte-at-a-time
table-driven CRC runs at about 400 megabytes a second on one core, some eight cycles a byte,
because the table load is a serial dependency in the loop. That number decided the shape of the
sweeps.

## Proving what cannot be counted

`src/verification.rs` holds 17 Kani harnesses, and each one has a falsification patch in
`falsifications/` named `<module>.<harness>.patch` that the `falsify.py` script in the `helpers`
folder of [partsfoundry/crate-workflows](https://github.com/partsfoundry/crate-workflows), run
with `python3`, replays. The [README](../README.md) names the install steps, the tested Kani
version and where the harnesses live.

Among the harnesses complete over their whole domain rather than bounded are
`a_headers_fields_survive_the_round_trip` (every value of all nine header fields),
`an_entry_survives_the_round_trip` (all 2^1024 entries), `a_guid_survives_the_on_disk_layout` (all
2^128 on-disk identifiers), `the_header_fields_partition_the_block` (every 512-byte block, with no
two fields sharing a byte) and `overlap_is_exactly_sharing_a_block`. The last one is pure integer
comparison, and it states the property as its definition (the intersection is non-empty) rather
than as the implementation, so the proof is not the code compared against itself.

### Why the CRC harnesses are bounded at 8 bytes or fewer

CRC-32 is a shift and exclusive or over every bit of the input, so the formula the solver gets
grows with the byte count. The bound does not buy "CRC-32 is correct for short inputs", which
would be a nearly worthless claim. It buys the *structure*: the table-driven implementation agrees
with the bitwise definition, and a changed byte always changes the answer. Both are properties of
the algorithm rather than of the length, and the sweeps above cover exhaustively the lengths that
actually occur (92 bytes, 16 KiB), over bytes real tools wrote.

The table-versus-definition harness earns its keep because a `const` expression derives the table
from the polynomial. A wrong table that happened to be self-consistent would round-trip our own
output perfectly. It would pass every test in the suite except the published check values, and it
would fail on every real disk.

### A symbolic CRC is expensive, and it decided the shape of two harnesses

The first attempt at the header round trip went through `encode_into` and `decode`, so the formula
carried two 92-byte CRCs over symbolic bytes, and it ran 274 seconds without finishing. The
measured reason shows in the two CRC harnesses: one table CRC plus one bitwise CRC over 8 symbolic
bytes takes 20 seconds, and two table CRCs over the same 8 bytes take 33 seconds. So a table CRC
costs the solver roughly five times what a bitwise one costs. A table lookup on a symbolic index
is a 256-way multiplexer, and there is one per byte from the first symbolic byte onward.

So `Header` grew a `decode_fields`/`encode_fields` pair, and the round trip runs as two halves.
They compose for a reason a reader can check in three lines of source. Everything `encode_into`
adds is four bytes at offset 16; everything `decode` adds is checks; and the CRC field is not one
of the nine fields, so neither half can disturb the other. The split also separates two different
claims: the layout, and the integrity.

`create_never_lays_out_a_table_parse_would_reject` moved for the same reason. A byte-level version
holds four symbolic CRC chains and did not finish either. The byte-level identity moves instead to
where a complete proof is possible, in `tests/real_disks.rs`:
`PartitionTable::create` reproduces `sgdisk`'s header block, its backup header block and its 16 KiB
entry array exactly. What that test cannot do is vary the disk size, so the harness takes that
dimension and asserts every geometry rule `PartitionTable::parse` enforces on what
`PartitionTable::create` produced, for every disk size a `u64` holds. A writer that emits a table
its own reader rejects is the worst failure available to this crate, and an unusual disk size is
exactly where such a bug would hide.

### `parse` is total, on one bounded shape

`parse` earns a totality proof of its own, because a panic on hostile input is the failure a caller
cannot recover from. Three harnesses split the work along the layering:
`the_entry_array_check_is_total` refuses every header whose count or entry size it cannot accept, so
`the_table_checks_are_total_on_one_entry` and `the_partition_checks_are_total_on_one_entry` only
have to quantify over what gets past it. Together with the two `Header::decode` stages and
`the_header_fields_partition_the_block`, they make `parse` total on a 512-byte block with a
one-entry array, which is the bounded shape `parse` is proven total on.

The CRC harnesses bound their inputs: `crc32_matches_its_bitwise_definition` covers 8-byte
inputs and `the_header_crc_in_pieces_is_the_crc_of_the_whole` covers 2-byte inputs cut into
pieces (`PIECES_BYTES = 2`), while `crc32` runs over any length and, on that 512-byte block,
`Header::decode` covers 92 to 512 bytes. The totality argument for those longer inputs rests on
inspection rather than on Kani. `the_header_checks_before_the_crc_are_total` takes any 92 header
bytes and leaves the other 420 bytes of the block zero. For a nonzero byte there, the argument rests
on inspection and on the host tests.

Two of the three totality harnesses use Kani stubs. The model checker cannot see through the
moved header that the entry count is one, and with the real checks it unrolls the partition loops
to the bound, which does not finish. So each harness replaces a function with a stand-in that
returns anything its own harness proves the real function can return:
`the_entry_array_check_is_total` replaces `crc32` with any value at all,
`the_table_checks_are_total_on_one_entry` replaces `check_entry_array` and `check_partitions` with
either answer, and `the_partition_checks_are_total_on_one_entry` runs the real code. The manifest's
`[package.metadata.kani]` table turns the stubbing feature on, so Kani and the falsification replay
both run from the crate directory and pass no flag.

## Why each module exists

**`crc.rs` keeps two implementations of one CRC.** `crc32` is table-driven because the exhaustive
mutation tests run it a hundred thousand times over a 16 KiB entry array, where eight shifts a
byte would turn a two-second test into a twenty-second one. A `const` expression derives the table
from the polynomial, which is a second place a bug can hide, so the bitwise form stays beside it
with a Kani harness holding the two equal. The optimization and its definition sit side by side,
rather than the optimization alone and a comment claiming it is right. Nothing about the choice of
CRC-32 is creative: wrong by one bit, and no real disk parses.

**The header's declared size grows only on paper.** `Header::decode` accepts a declared header size
above 92 and covers the extra bytes with the CRC. Nothing writes anything but 92, and a revision
that grew the header would have to change the revision field too, which this crate refuses outright
for anything but 1.0. So the larger size passes review and never occurs.

**An entry carries two identifiers, and they do different jobs.** The type GUID says what a
partition is for and is a shared constant; `guid::types` names the well-known ones. The unique GUID
names one partition, minted once and never reused. Confusing the two is how an operating system
comes to believe that two partitions are the same one. A system that mints a private type GUID for
its own partitions keeps it with that system rather than here, and `guid::types::name` answers
`None` for one it does not know, so a tool prints the raw identifier.

**`span.rs` says where to read.** A GPT counts in the logical blocks of its disk, which this crate
accepts from 512 to 4096 bytes, while a block device may move one 4096-byte block per request. On a
disk with 512-byte blocks, for example, reading the primary header means reading the transfer block
that holds it and taking the right slice of the buffer, and the 33 blocks of the backup table
straddle a boundary that depends on the disk's size. A wrong offset reads plausible wrong bytes and
the CRC then blames a good table, so `Span::covering` and `Span::buffer_size_bytes` are one tested
pair of functions instead of arithmetic repeated at each call site.

**`master_boot_record` fits the protective record to any accepted block size.** The record, its
write and its check belong to the crate of the same name; this module applies them to the first 512
bytes of a block that may be larger.

**Units are types.** A logical block address, a block size, a byte offset and a byte length are
distinct wrappers around the underlying integer (`LogicalBlockAddress`, `BlockSize`, `ByteOffset`
and `ByteLength`). Passing one where another belongs does not compile, rather than reading the
wrong bytes or rejecting a good table.

## What the crate does not do

- **No I/O, by design.** Somebody still has to read block 1. That belongs to the caller, which owns
  the device, the read and the retry. `span` computes where to read and does no reading.
- **No unique identifier generation.** `Entry::new` takes both identifiers from the caller. An
  identifier that is not random is not unique, this crate holds no randomness, and minting one from
  a counter would be worse than refusing. A caller with an entropy source stamps a version-4
  identifier from bytes it already holds, with `uuid::Builder::from_random_bytes`, and hands the
  result in.
- **No alignment policy.** `PartitionTable::create` places partitions exactly where a caller says.
  The 2048-block (1 MiB) convention that keeps a partition off an erase-block boundary is policy,
  and a format crate that silently moved a partition would be doing policy behind its caller's
  back.
- **Entry sizes above 128 bytes read as 128.** The specification allows the entry to grow, nothing
  writes a bigger one, and decoding the first 128 bytes while ignoring the rest is what a reader
  that does not know a later revision can honestly do.
- **The reserved-tail check is the strictest rule here, and the likeliest to need relaxing.** UEFI
  2.10 section 5.3.2 says the block after the 92-byte header must be zero, both fixtures comply, and
  a header with a perfectly good CRC still fails if one byte after it is not zero. A real disk that
  trips it wants the check relaxed and the disk recorded, never the CRC weakened.
- **A native 4K disk has a test but no witness.** The block size comes from the length of the
  block a caller passes, a test builds and parses a 4096-byte-block table, and no real native-4K
  disk has been through it.
