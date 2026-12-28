//! **Why a table was refused**, and how each refusal reads.
//!
//! Name: ratified 2026-11-20.

use crate::{BlockSize, ByteOffset, LogicalBlockAddress};

/// Everything this crate refuses, and why.
///
/// One variant per rule, carrying the numbers that make the failure diagnosable, because "invalid
/// GPT" is useless to somebody holding the only copy of their data.
///
/// Every variant with named fields is `#[non_exhaustive]`, so a caller outside this crate reads
/// its fields with pattern matching and cannot build one.
///
/// # Examples
///
/// A named-field variant cannot be built from outside the crate.
///
/// ```compile_fail
/// use globally_unique_id_partition_table::Error;
/// let _ = Error::Revision { found: 2 };
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum Error {
    /// A buffer offered as one logical block is under 512 bytes. See
    /// [`is_block_size_ok`](crate::is_block_size_ok).
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    BlockSizeTooSmall {
        /// The length of the block the caller supplied, in bytes.
        ///
        /// Name: ratified 2026-12-27.
        size_bytes: BlockSize,
    },
    /// A buffer offered as one logical block is over 4096 bytes. See
    /// [`is_block_size_ok`](crate::is_block_size_ok).
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    BlockSizeTooLarge {
        /// The length of the block the caller supplied, in bytes.
        ///
        /// Name: ratified 2026-12-27.
        size_bytes: BlockSize,
    },
    /// A buffer offered as one logical block is between 512 and 4096 bytes and is not a power of
    /// two. See [`is_block_size_ok`](crate::is_block_size_ok).
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    BlockSizeNotPowerOfTwo {
        /// The length of the block the caller supplied, in bytes.
        ///
        /// Name: ratified 2026-12-27.
        size_bytes: BlockSize,
    },
    /// The eight bytes at offset 0 are not `EFI PART`. Usually means "this disk has no GPT",
    /// which is a normal answer rather than a corruption.
    Signature,
    /// A revision other than [`header::REVISION`](crate::header::REVISION). Refused rather than guessed at.
    #[non_exhaustive]
    Revision {
        /// The revision the header declares.
        ///
        /// Name: ratified 2026-12-27.
        found: u32,
    },
    /// `HeaderSize` is under 92 bytes.
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    HeaderSizeTooSmall {
        /// The header size the header declares, in bytes.
        ///
        /// Name: ratified 2026-12-27.
        size_bytes: u32,
    },
    /// `HeaderSize` is past the end of the block.
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    HeaderSizePastBlock {
        /// The header size the header declares, in bytes.
        ///
        /// Name: ratified 2026-12-27.
        size_bytes: u32,
    },
    /// The reserved `u32` at offset 20 is not zero.
    ReservedNotZero,
    /// A non-zero byte after the header in its block, which UEFI 2.10 section 5.3.2 forbids.
    BlockTailNotZero,
    /// The header's own CRC does not match its bytes. Something rewrote part of the header.
    #[non_exhaustive]
    HeaderCrc {
        /// The CRC the header stores.
        stored: u32,
        /// The CRC computed over the header bytes.
        computed: u32,
    },
    /// `SizeOfPartitionEntry` is under 128 bytes.
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    EntrySizeTooSmall {
        /// The entry size the header declares, in bytes.
        ///
        /// Name: ratified 2026-12-27.
        size_bytes: u32,
    },
    /// `SizeOfPartitionEntry` is not a multiple of 8.
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    EntrySizeNotMultipleOfEight {
        /// The entry size the header declares, in bytes.
        ///
        /// Name: ratified 2026-12-27.
        size_bytes: u32,
    },
    /// `NumberOfPartitionEntries` is zero.
    ///
    /// Name: ratified 2026-12-27.
    ZeroEntryCount,
    /// `NumberOfPartitionEntries` is so large that the array cannot be addressed.
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    EntryCountOverflow {
        /// The entry count the header declares.
        ///
        /// Name: ratified 2026-12-27.
        entry_count: u32,
    },
    /// The caller supplied fewer entry-array bytes than the header says the array has. Not a
    /// corrupt disk: a caller that read too few blocks.
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    EntryArrayTruncated {
        /// The bytes the header says the array has.
        ///
        /// Name: ratified 2026-12-27.
        needed_bytes: usize,
        /// The bytes the caller supplied.
        ///
        /// Name: ratified 2026-12-27.
        supplied_length_bytes: usize,
    },
    /// [`PartitionTable::create`](crate::PartitionTable::create) was handed an entry-array buffer
    /// under one 128-byte entry.
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    EntryArrayTooShort {
        /// The length of the buffer the caller supplied, in bytes.
        ///
        /// Name: ratified 2026-12-27.
        supplied_length_bytes: usize,
    },
    /// [`PartitionTable::create`](crate::PartitionTable::create) was handed an entry-array buffer
    /// that is not a whole number of 128-byte entries. The buffer's size *is*
    /// `NumberOfPartitionEntries`, so it cannot be a fractional entry.
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    EntryArrayNotWholeEntry {
        /// The length of the buffer the caller supplied, in bytes.
        ///
        /// Name: ratified 2026-12-27.
        supplied_length_bytes: usize,
    },
    /// [`PartitionTable::create`](crate::PartitionTable::create) was handed an entry-array buffer
    /// holding more than `u32::MAX` entries.
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    EntryArrayTooManyEntries {
        /// The length of the buffer the caller supplied, in bytes.
        ///
        /// Name: ratified 2026-12-27.
        supplied_length_bytes: usize,
    },
    /// The entry array's CRC does not match the header's record of it. Either the array is
    /// corrupt or it was read from the wrong block: the header's array location is not always
    /// block 2.
    #[non_exhaustive]
    EntryArrayCrc {
        /// The CRC the header stores for the array.
        stored: u32,
        /// The CRC computed over the array bytes.
        computed: u32,
    },
    /// [`PartitionTable::parse`](crate::PartitionTable::parse) was given a header that says it lives
    /// somewhere other than LBA 1. A backup header goes to
    /// [`PartitionTable::check_backup`](crate::PartitionTable::check_backup), which knows what to compare it
    /// against.
    #[non_exhaustive]
    NotPrimary {
        /// The block the header says it lives at.
        my_logical_block_address: LogicalBlockAddress,
    },
    /// [`PartitionTable::parse_backup`](crate::PartitionTable::parse_backup)
    /// was given a header that says it lives somewhere other than the last block of the disk.
    #[non_exhaustive]
    NotBackup {
        /// The block the header says it lives at.
        claimed_block: LogicalBlockAddress,
    },
    /// `FirstUsableLBA` is above `LastUsableLBA`, so the disk has no usable blocks at all.
    #[non_exhaustive]
    UsableRange {
        /// The header's first usable block.
        first: LogicalBlockAddress,
        /// The header's last usable block.
        last: LogicalBlockAddress,
    },
    /// A table method was handed a block whose length differs from the table's logical block size.
    ///
    /// Name: ratified 2026-12-27.
    #[non_exhaustive]
    BlockSizeMismatch {
        /// The logical block size the table counts in.
        ///
        /// Name: ratified 2026-12-27.
        table_logical_block_size_bytes: BlockSize,
        /// The length of the block the caller supplied.
        ///
        /// Name: ratified 2026-12-27.
        block_length_bytes: BlockSize,
    },
    /// The disk has no blocks at all.
    ///
    /// Name: ratified 2026-12-27.
    ZeroBlockCount,
    /// The table's address arithmetic overflows a `u64`.
    ///
    /// Name: ratified 2026-12-27.
    AddressOverflow,
    /// The primary entry array sits at or below the header at LBA 1.
    ///
    /// Name: ratified 2026-12-27.
    EntryArrayAtOrBelowHeader,
    /// The primary table runs into the usable range.
    ///
    /// Name: ratified 2026-12-27.
    PrimaryTableOverlapsUsable,
    /// The usable range reaches the backup array.
    ///
    /// Name: ratified 2026-12-27.
    UsableRangeReachesBackup,
    /// The disk is shorter than its backup table.
    ///
    /// Name: ratified 2026-12-27.
    DiskShorterThanBackup,
    /// The backup entry array runs into the backup header.
    ///
    /// Name: ratified 2026-12-27.
    BackupArrayOverlapsHeader,
    /// A used entry with `last_logical_block_address < first_logical_block_address`, which is not a partition.
    #[non_exhaustive]
    PartitionRange {
        /// The entry's zero-based index in the array.
        index: usize,
        /// The entry's byte offset in the supplied array. Add the array's own position on the disk
        /// first to get the offset from the start of the disk.
        ///
        /// Name: ratified 2026-12-27.
        offset: ByteOffset,
    },
    /// A used entry that starts below `FirstUsableLBA` or ends above `LastUsableLBA`. This is the
    /// check that catches a table copied onto a smaller disk.
    #[non_exhaustive]
    PartitionOutsideUsable {
        /// The entry's zero-based index in the array.
        index: usize,
        /// The entry's byte offset in the supplied array. Add the array's own position on the disk
        /// first to get the offset from the start of the disk.
        ///
        /// Name: ratified 2026-12-27.
        offset: ByteOffset,
    },
    /// Two used entries claim a block in common. Zero-indexed, and always reported with the lower
    /// index first.
    #[non_exhaustive]
    PartitionsOverlap {
        /// The lower entry index.
        first: usize,
        /// The higher entry index.
        second: usize,
        /// The higher entry's byte offset in the supplied array. Add the array's own position on
        /// the disk first to get the offset from the start of the disk.
        ///
        /// Name: ratified 2026-12-27.
        offset: ByteOffset,
    },
    /// The backup header disagrees with the primary about something they must agree on.
    Backup(BackupMismatchError),
    /// The protective MBR at LBA 0 is wrong. See [`MasterBootRecordError`].
    ///
    /// Name: ratified 2026-11-20.
    #[doc(alias = "MBR")]
    MasterBootRecord(MasterBootRecordError),
    /// [`PartitionTable::create`](crate::PartitionTable::create) was asked to build a table on a disk with
    /// no room for the tables themselves.
    #[non_exhaustive]
    DiskTooSmall {
        /// The blocks the disk has.
        blocks: u64,
        /// The fewest blocks a table of this shape fits on.
        ///
        /// Name: ratified 2026-12-27.
        needed_blocks: u64,
    },
    /// More partitions than the entry array has room for.
    #[non_exhaustive]
    TooManyPartitions {
        /// The partitions the caller supplied.
        ///
        /// Name: ratified 2026-12-27.
        supplied_partitions: usize,
        /// The entries the array holds.
        ///
        /// Name: ratified 2026-12-27.
        maximum_entries: u32,
    },
}

/// The header and the device disagree about the disk's size.
///
/// Name: ratified 2026-12-27.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct DiskSizeError {
    /// The blocks the header says the disk has.
    ///
    /// Name: ratified 2026-12-27.
    pub header_blocks: u64,
    /// The blocks the device has.
    ///
    /// Name: ratified 2026-12-27.
    pub device_blocks: u64,
}

/// Why [`Entry::with_name`](crate::Entry::with_name) refused a partition name.
///
/// Name: ratified 2026-12-27.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum EntryNameError {
    /// The name does not fit in 36 UTF-16 code units.
    ///
    /// Name: ratified 2026-12-27.
    NameTooLong,
}

/// Why [`Entry::name_utf8`](crate::Entry::name_utf8) refused an output buffer.
///
/// Name: ratified 2026-12-27.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum EntryNameBufferError {
    /// The output buffer is too small for the partition name.
    ///
    /// Name: ratified 2026-12-27.
    NameBufferTooSmall,
}

/// Which field the backup header disagreed with the primary on.
///
/// Every one of these is a field the two copies must hold identically, so a mismatch means one of
/// them was written by something that did not update the other. That is usually a resize or a
/// clone-to-a-different-disk, and it is exactly the state where guessing which copy is right does
/// real damage.
///
/// Name: ratified 2026-12-27.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum BackupMismatchError {
    /// The backup does not think it lives where the primary says it does.
    ///
    /// Name: ratified 2026-11-20.
    #[doc(alias = "MyLBA")]
    MyLogicalBlockAddress,
    /// The backup does not point back at the primary.
    ///
    /// Name: ratified 2026-11-20.
    #[doc(alias = "AlternateLBA")]
    AlternateLogicalBlockAddress,
    /// Different disk GUIDs: these are two different disks' tables.
    DiskGuid,
    /// `FirstUsableLBA` differs.
    ///
    /// Name: ratified 2026-11-20.
    #[doc(alias = "FirstUsableLBA")]
    FirstUsableLogicalBlockAddress,
    /// `LastUsableLBA` differs.
    ///
    /// Name: ratified 2026-11-20.
    #[doc(alias = "LastUsableLBA")]
    LastUsableLogicalBlockAddress,
    /// `NumberOfPartitionEntries` differs.
    EntryCount,
    /// `SizeOfPartitionEntry` differs.
    ///
    /// Name: ratified 2026-12-27.
    EntrySize,
    /// The two copies of the entry array are not the same array.
    EntryArrayCrc,
    /// The backup's array is not immediately below the backup header, where it must be.
    ///
    /// Name: ratified 2026-11-20.
    #[doc(alias = "PartitionEntryLBA")]
    EntryArrayLogicalBlockAddress,
}

/// Why [`Span::covering`](crate::span::Span::covering) or
/// [`Span::buffer_size_bytes`](crate::span::Span::buffer_size_bytes) refused a range.
///
/// Name: ratified 2026-12-27.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum SpanError {
    /// The transfer size is zero, so no block covers any byte.
    ///
    /// Name: ratified 2026-12-27.
    ZeroTransferSize,
    /// The wanted range has a length of zero, so it covers no block.
    ///
    /// Name: ratified 2026-12-27.
    ZeroLength,
    /// The range's last byte, counted from the start of its first transfer block, overflows a
    /// `u64`.
    ///
    /// Name: ratified 2026-12-27.
    RangeOverflow,
    /// The run of blocks is past the end of a 64-bit block address.
    ///
    /// Name: ratified 2026-12-27.
    BlockOverflow,
    /// The buffer size overflows a 64-bit byte count.
    ///
    /// Name: ratified 2026-12-27.
    BufferOverflow,
    /// The buffer size does not fit this host's `usize`.
    ///
    /// Name: ratified 2026-12-27.
    BufferTooLarge,
}

/// Why [`Entry::blocks`](crate::Entry::blocks) refused a block range.
///
/// Name: ratified 2026-12-27.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum EntryRangeError {
    /// The last logical block address is below the first.
    ///
    /// Name: ratified 2026-12-27.
    EndsBeforeStart,
    /// The inclusive block count does not fit a `u64`.
    ///
    /// Name: ratified 2026-12-27.
    SizeOverflow,
}

/// What is wrong with the protective MBR:
/// [`::master_boot_record::protective::ValidateError`], under the name this crate's
/// [`Error::MasterBootRecord`] carries.
#[doc(alias = "MBR")]
pub use ::master_boot_record::protective::ValidateError as MasterBootRecordError;

fn fmt_block_size_too_small(
    f: &mut core::fmt::Formatter<'_>,
    size_bytes: BlockSize,
) -> core::fmt::Result {
    write!(
        f,
        "logical block size {} is under 512 bytes",
        size_bytes.size_bytes()
    )
}

fn fmt_block_size_too_large(
    f: &mut core::fmt::Formatter<'_>,
    size_bytes: BlockSize,
) -> core::fmt::Result {
    write!(
        f,
        "logical block size {} is over 4096 bytes",
        size_bytes.size_bytes()
    )
}

fn fmt_block_size_not_power_of_two(
    f: &mut core::fmt::Formatter<'_>,
    size_bytes: BlockSize,
) -> core::fmt::Result {
    write!(
        f,
        "logical block size {} is not a power of two",
        size_bytes.size_bytes()
    )
}

fn fmt_header_crc(
    f: &mut core::fmt::Formatter<'_>,
    stored: u32,
    computed: u32,
) -> core::fmt::Result {
    write!(f, "header CRC {stored:#010x}, computed {computed:#010x}")
}

fn fmt_entry_array_truncated(
    f: &mut core::fmt::Formatter<'_>,
    needed_bytes: usize,
    supplied_length_bytes: usize,
) -> core::fmt::Result {
    write!(
        f,
        "entry array needs {needed_bytes} bytes, {supplied_length_bytes} supplied"
    )
}

fn fmt_entry_array_too_short(
    f: &mut core::fmt::Formatter<'_>,
    supplied_length_bytes: usize,
) -> core::fmt::Result {
    write!(
        f,
        "{supplied_length_bytes} bytes is under one 128-byte entry"
    )
}

fn fmt_entry_array_not_whole_entry(
    f: &mut core::fmt::Formatter<'_>,
    supplied_length_bytes: usize,
) -> core::fmt::Result {
    write!(
        f,
        "{supplied_length_bytes} bytes is not a whole number of 128-byte entries"
    )
}

fn fmt_entry_array_too_many_entries(
    f: &mut core::fmt::Formatter<'_>,
    supplied_length_bytes: usize,
) -> core::fmt::Result {
    write!(
        f,
        "{supplied_length_bytes} bytes holds more than u32::MAX entries"
    )
}

fn fmt_entry_array_crc(
    f: &mut core::fmt::Formatter<'_>,
    stored: u32,
    computed: u32,
) -> core::fmt::Result {
    write!(
        f,
        "entry array CRC {stored:#010x}, computed {computed:#010x}"
    )
}

fn fmt_not_primary(
    f: &mut core::fmt::Formatter<'_>,
    my_logical_block_address: LogicalBlockAddress,
) -> core::fmt::Result {
    write!(
        f,
        "header says it lives at LBA {}, not 1",
        my_logical_block_address.get()
    )
}

fn fmt_not_backup(
    f: &mut core::fmt::Formatter<'_>,
    claimed_block: LogicalBlockAddress,
) -> core::fmt::Result {
    write!(
        f,
        "header says it lives at LBA {}, not the last block",
        claimed_block.get()
    )
}

fn fmt_usable_range(
    f: &mut core::fmt::Formatter<'_>,
    first: LogicalBlockAddress,
    last: LogicalBlockAddress,
) -> core::fmt::Result {
    write!(f, "usable range {}..={} is empty", first.get(), last.get())
}

fn fmt_block_size_mismatch(
    f: &mut core::fmt::Formatter<'_>,
    table_logical_block_size_bytes: BlockSize,
    block_length_bytes: BlockSize,
) -> core::fmt::Result {
    write!(
        f,
        "the table uses {}-byte logical blocks, the block is {} bytes",
        table_logical_block_size_bytes.size_bytes(),
        block_length_bytes.size_bytes()
    )
}

fn fmt_partition_range(
    f: &mut core::fmt::Formatter<'_>,
    index: usize,
    offset: ByteOffset,
) -> core::fmt::Result {
    write!(
        f,
        "partition {index} ends before it starts at byte offset {}",
        offset.offset_bytes()
    )
}

fn fmt_partition_outside_usable(
    f: &mut core::fmt::Formatter<'_>,
    index: usize,
    offset: ByteOffset,
) -> core::fmt::Result {
    write!(
        f,
        "partition {index} is outside the usable range at byte offset {}",
        offset.offset_bytes()
    )
}

fn fmt_partitions_overlap(
    f: &mut core::fmt::Formatter<'_>,
    first: usize,
    second: usize,
    offset: ByteOffset,
) -> core::fmt::Result {
    write!(
        f,
        "partitions {first} and {second} overlap at byte offset {}",
        offset.offset_bytes()
    )
}

fn fmt_disk_too_small(
    f: &mut core::fmt::Formatter<'_>,
    blocks: u64,
    needed_blocks: u64,
) -> core::fmt::Result {
    write!(
        f,
        "{blocks} blocks is too small for a GPT, {needed_blocks} needed"
    )
}

fn fmt_too_many_partitions(
    f: &mut core::fmt::Formatter<'_>,
    supplied_partitions: usize,
    maximum_entries: u32,
) -> core::fmt::Result {
    write!(
        f,
        "{supplied_partitions} partitions, room for {maximum_entries}"
    )
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match *self {
            Error::BlockSizeTooSmall { size_bytes } => fmt_block_size_too_small(f, size_bytes),
            Error::BlockSizeTooLarge { size_bytes } => fmt_block_size_too_large(f, size_bytes),
            Error::BlockSizeNotPowerOfTwo { size_bytes } => {
                fmt_block_size_not_power_of_two(f, size_bytes)
            }
            Error::Signature => f.write_str("no EFI PART signature: this is not a GPT header"),
            Error::Revision { found } => {
                write!(f, "GPT revision {found:#010x} is not 1.0")
            }
            Error::HeaderSizeTooSmall { size_bytes } => {
                write!(f, "header size {size_bytes} is under 92 bytes")
            }
            Error::HeaderSizePastBlock { size_bytes } => {
                write!(f, "header size {size_bytes} is past the block")
            }
            Error::ReservedNotZero => {
                f.write_str("the reserved word at header offset 20 is not zero")
            }
            Error::BlockTailNotZero => {
                f.write_str("the reserved tail of the header block is not zero")
            }
            Error::HeaderCrc { stored, computed } => fmt_header_crc(f, stored, computed),
            Error::EntrySizeTooSmall { size_bytes } => {
                write!(f, "entry size {size_bytes} is under 128 bytes")
            }
            Error::EntrySizeNotMultipleOfEight { size_bytes } => {
                write!(f, "entry size {size_bytes} is not a multiple of 8")
            }
            Error::ZeroEntryCount => f.write_str("the entry count is zero"),
            Error::EntryCountOverflow { entry_count } => {
                write!(f, "entry count {entry_count} overflows the address space")
            }
            Error::EntryArrayTruncated {
                needed_bytes,
                supplied_length_bytes,
            } => fmt_entry_array_truncated(f, needed_bytes, supplied_length_bytes),
            Error::EntryArrayTooShort {
                supplied_length_bytes,
            } => fmt_entry_array_too_short(f, supplied_length_bytes),
            Error::EntryArrayNotWholeEntry {
                supplied_length_bytes,
            } => fmt_entry_array_not_whole_entry(f, supplied_length_bytes),
            Error::EntryArrayTooManyEntries {
                supplied_length_bytes,
            } => fmt_entry_array_too_many_entries(f, supplied_length_bytes),
            Error::EntryArrayCrc { stored, computed } => fmt_entry_array_crc(f, stored, computed),
            Error::NotPrimary {
                my_logical_block_address,
            } => fmt_not_primary(f, my_logical_block_address),
            Error::NotBackup { claimed_block } => fmt_not_backup(f, claimed_block),
            Error::UsableRange { first, last } => fmt_usable_range(f, first, last),
            Error::BlockSizeMismatch {
                table_logical_block_size_bytes,
                block_length_bytes,
            } => fmt_block_size_mismatch(f, table_logical_block_size_bytes, block_length_bytes),
            Error::ZeroBlockCount => f.write_str("the disk has no blocks"),
            Error::AddressOverflow => f.write_str("the table's address arithmetic overflows"),
            Error::EntryArrayAtOrBelowHeader => {
                f.write_str("the primary entry array is at or below the header")
            }
            Error::PrimaryTableOverlapsUsable => {
                f.write_str("the primary table runs into the usable range")
            }
            Error::UsableRangeReachesBackup => {
                f.write_str("the usable range reaches the backup array")
            }
            Error::DiskShorterThanBackup => {
                f.write_str("the disk is shorter than its backup table")
            }
            Error::BackupArrayOverlapsHeader => {
                f.write_str("the backup entry array runs into the backup header")
            }
            Error::PartitionRange { index, offset } => fmt_partition_range(f, index, offset),
            Error::PartitionOutsideUsable { index, offset } => {
                fmt_partition_outside_usable(f, index, offset)
            }
            Error::PartitionsOverlap {
                first,
                second,
                offset,
            } => fmt_partitions_overlap(f, first, second, offset),
            Error::Backup(_) => f.write_str("the backup header disagrees with the primary"),
            Error::MasterBootRecord(_) => f.write_str("the protective MBR is wrong"),
            Error::DiskTooSmall {
                blocks,
                needed_blocks,
            } => fmt_disk_too_small(f, blocks, needed_blocks),
            Error::TooManyPartitions {
                supplied_partitions,
                maximum_entries,
            } => fmt_too_many_partitions(f, supplied_partitions, maximum_entries),
        }
    }
}

impl core::error::Error for Error {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Error::Backup(m) => Some(m),
            Error::MasterBootRecord(p) => Some(p),
            _ => None,
        }
    }
}

impl core::fmt::Display for DiskSizeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "the header describes {} blocks, the device has {}",
            self.header_blocks, self.device_blocks
        )
    }
}

impl core::error::Error for DiskSizeError {}

impl core::fmt::Display for EntryNameError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            EntryNameError::NameTooLong => "the partition name does not fit 36 UTF-16 code units",
        })
    }
}

impl core::error::Error for EntryNameError {}

impl core::fmt::Display for EntryNameBufferError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            EntryNameBufferError::NameBufferTooSmall => {
                "the output buffer is too small for the partition name"
            }
        })
    }
}

impl core::error::Error for EntryNameBufferError {}

impl core::fmt::Display for SpanError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            SpanError::ZeroTransferSize => "a transfer size of zero covers no block",
            SpanError::ZeroLength => "a zero-length range covers no block",
            SpanError::RangeOverflow => {
                "the range's last byte, counted from the start of its first transfer block, overflows a 64-bit count"
            }
            SpanError::BlockOverflow => {
                "the run of blocks is past the end of a 64-bit block address"
            }
            SpanError::BufferOverflow => "the buffer size overflows a 64-bit byte count",
            SpanError::BufferTooLarge => "the buffer size does not fit this host's usize",
        })
    }
}

impl core::error::Error for SpanError {}

impl core::fmt::Display for EntryRangeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            EntryRangeError::EndsBeforeStart => "the partition ends before it starts",
            EntryRangeError::SizeOverflow => "the partition's block count overflows a 64-bit count",
        })
    }
}

impl core::error::Error for EntryRangeError {}

impl core::fmt::Display for BackupMismatchError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            BackupMismatchError::MyLogicalBlockAddress => "the backup header has a different MyLBA",
            BackupMismatchError::AlternateLogicalBlockAddress => {
                "the backup header has a different AlternateLBA"
            }
            BackupMismatchError::DiskGuid => "the backup header has a different disk GUID",
            BackupMismatchError::FirstUsableLogicalBlockAddress => {
                "the backup header has a different FirstUsableLBA"
            }
            BackupMismatchError::LastUsableLogicalBlockAddress => {
                "the backup header has a different LastUsableLBA"
            }
            BackupMismatchError::EntryCount => {
                "the backup header has a different NumberOfPartitionEntries"
            }
            BackupMismatchError::EntrySize => {
                "the backup header has a different SizeOfPartitionEntry"
            }
            BackupMismatchError::EntryArrayCrc => "the backup entry array has a different CRC",
            BackupMismatchError::EntryArrayLogicalBlockAddress => {
                "the backup entry array is not immediately below the backup header"
            }
        })
    }
}

impl core::error::Error for BackupMismatchError {}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::string::{String, ToString};
    use std::vec::Vec;

    use super::*;

    fn assert_messages_distinct<T: core::fmt::Display + core::fmt::Debug>(all: &[T]) {
        let rendered: Vec<String> = all.iter().map(ToString::to_string).collect();
        for (i, a) in rendered.iter().enumerate() {
            assert!(!a.is_empty(), "{:?} renders nothing", all[i]);
            for (j, b) in rendered.iter().enumerate().skip(i + 1) {
                assert_ne!(a, b, "{:?} and {:?} read the same", all[i], all[j]);
            }
        }
    }

    /// **Every refusal reads as its own sentence.** The message is what a person sees when a disk
    /// will not open, so two checks that rendered the same text would leave them unable to tell
    /// which one failed. One value of every variant, each rendered, and no two alike.
    #[test]
    fn every_refusal_renders_a_distinct_message() {
        let all = [
            Error::BlockSizeTooSmall {
                size_bytes: BlockSize::new(100),
            },
            Error::BlockSizeTooLarge {
                size_bytes: BlockSize::new(8192),
            },
            Error::BlockSizeNotPowerOfTwo {
                size_bytes: BlockSize::new(1000),
            },
            Error::Signature,
            Error::Revision { found: 2 },
            Error::HeaderSizeTooSmall { size_bytes: 10 },
            Error::HeaderSizePastBlock { size_bytes: 513 },
            Error::ReservedNotZero,
            Error::BlockTailNotZero,
            Error::HeaderCrc {
                stored: 1,
                computed: 2,
            },
            Error::EntrySizeTooSmall { size_bytes: 7 },
            Error::EntrySizeNotMultipleOfEight { size_bytes: 132 },
            Error::ZeroEntryCount,
            Error::EntryCountOverflow {
                entry_count: 0xFFFF_FFFF,
            },
            Error::EntryArrayTruncated {
                needed_bytes: 2,
                supplied_length_bytes: 1,
            },
            Error::EntryArrayTooShort {
                supplied_length_bytes: 1,
            },
            Error::EntryArrayNotWholeEntry {
                supplied_length_bytes: 3,
            },
            Error::EntryArrayTooManyEntries {
                supplied_length_bytes: usize::MAX,
            },
            Error::EntryArrayCrc {
                stored: 1,
                computed: 2,
            },
            Error::NotPrimary {
                my_logical_block_address: LogicalBlockAddress::new(9),
            },
            Error::NotBackup {
                claimed_block: LogicalBlockAddress::new(9),
            },
            Error::UsableRange {
                first: LogicalBlockAddress::new(5),
                last: LogicalBlockAddress::new(4),
            },
            Error::BlockSizeMismatch {
                table_logical_block_size_bytes: BlockSize::new(512),
                block_length_bytes: BlockSize::new(1024),
            },
            Error::ZeroBlockCount,
            Error::AddressOverflow,
            Error::EntryArrayAtOrBelowHeader,
            Error::PrimaryTableOverlapsUsable,
            Error::UsableRangeReachesBackup,
            Error::DiskShorterThanBackup,
            Error::BackupArrayOverlapsHeader,
            Error::PartitionRange {
                index: 1,
                offset: ByteOffset::new(2),
            },
            Error::PartitionOutsideUsable {
                index: 1,
                offset: ByteOffset::new(2),
            },
            Error::PartitionsOverlap {
                first: 0,
                second: 1,
                offset: ByteOffset::new(2),
            },
            Error::Backup(BackupMismatchError::DiskGuid),
            Error::MasterBootRecord(MasterBootRecordError::Signature),
            Error::DiskTooSmall {
                blocks: 1,
                needed_blocks: 68,
            },
            Error::TooManyPartitions {
                supplied_partitions: 200,
                maximum_entries: 128,
            },
        ];
        assert_messages_distinct(&all);
    }

    #[test]
    fn the_value_error_types_render_distinct_messages() {
        assert_messages_distinct(&[
            SpanError::ZeroTransferSize,
            SpanError::ZeroLength,
            SpanError::RangeOverflow,
            SpanError::BlockOverflow,
            SpanError::BufferOverflow,
            SpanError::BufferTooLarge,
        ]);
        assert_messages_distinct(&[
            EntryRangeError::EndsBeforeStart,
            EntryRangeError::SizeOverflow,
        ]);
        assert_messages_distinct(&[EntryNameError::NameTooLong]);
        assert_messages_distinct(&[EntryNameBufferError::NameBufferTooSmall]);
        assert_messages_distinct(&[DiskSizeError {
            header_blocks: 8,
            device_blocks: 9,
        }]);
        assert_messages_distinct(&[
            BackupMismatchError::MyLogicalBlockAddress,
            BackupMismatchError::AlternateLogicalBlockAddress,
            BackupMismatchError::DiskGuid,
            BackupMismatchError::FirstUsableLogicalBlockAddress,
            BackupMismatchError::LastUsableLogicalBlockAddress,
            BackupMismatchError::EntryCount,
            BackupMismatchError::EntrySize,
            BackupMismatchError::EntryArrayCrc,
            BackupMismatchError::EntryArrayLogicalBlockAddress,
        ]);
        assert_wrapped_errors_are_chained();
        assert_messages_distinct(&[
            MasterBootRecordError::Signature,
            MasterBootRecordError::NoProtectiveRecord,
            MasterBootRecordError::DuplicateRecord { index: 1 },
            MasterBootRecordError::StartLogicalBlockAddress(2),
            MasterBootRecordError::SizeBlocks(3),
        ]);
    }

    /// The two wrapping variants return the wrapped error from `source` and leave its text out of
    /// their own `Display`; every other variant has no source.
    fn assert_wrapped_errors_are_chained() {
        let backup = Error::Backup(BackupMismatchError::DiskGuid);
        let mbr = Error::MasterBootRecord(MasterBootRecordError::Signature);
        assert_eq!(
            core::error::Error::source(&backup).map(ToString::to_string),
            Some(BackupMismatchError::DiskGuid.to_string())
        );
        assert_eq!(
            core::error::Error::source(&mbr).map(ToString::to_string),
            Some(MasterBootRecordError::Signature.to_string())
        );
        assert!(
            !backup
                .to_string()
                .contains(&BackupMismatchError::DiskGuid.to_string())
        );
        assert!(
            !mbr.to_string()
                .contains(&MasterBootRecordError::Signature.to_string())
        );
        assert_other_errors_have_no_source();
    }

    /// Every other `Error` variant has no source.
    fn assert_other_errors_have_no_source() {
        let others = [
            Error::BlockSizeTooSmall {
                size_bytes: BlockSize::new(100),
            },
            Error::BlockSizeTooLarge {
                size_bytes: BlockSize::new(8192),
            },
            Error::BlockSizeNotPowerOfTwo {
                size_bytes: BlockSize::new(1000),
            },
            Error::Signature,
            Error::Revision { found: 2 },
            Error::HeaderSizeTooSmall { size_bytes: 10 },
            Error::HeaderSizePastBlock { size_bytes: 513 },
            Error::ReservedNotZero,
            Error::BlockTailNotZero,
            Error::HeaderCrc {
                stored: 1,
                computed: 2,
            },
            Error::EntrySizeTooSmall { size_bytes: 7 },
            Error::EntrySizeNotMultipleOfEight { size_bytes: 132 },
            Error::ZeroEntryCount,
            Error::EntryCountOverflow {
                entry_count: 0xFFFF_FFFF,
            },
            Error::EntryArrayTruncated {
                needed_bytes: 2,
                supplied_length_bytes: 1,
            },
            Error::EntryArrayTooShort {
                supplied_length_bytes: 1,
            },
            Error::EntryArrayNotWholeEntry {
                supplied_length_bytes: 3,
            },
            Error::EntryArrayTooManyEntries {
                supplied_length_bytes: usize::MAX,
            },
            Error::EntryArrayCrc {
                stored: 1,
                computed: 2,
            },
            Error::NotPrimary {
                my_logical_block_address: LogicalBlockAddress::new(9),
            },
            Error::NotBackup {
                claimed_block: LogicalBlockAddress::new(9),
            },
            Error::UsableRange {
                first: LogicalBlockAddress::new(5),
                last: LogicalBlockAddress::new(4),
            },
            Error::BlockSizeMismatch {
                table_logical_block_size_bytes: BlockSize::new(512),
                block_length_bytes: BlockSize::new(1024),
            },
            Error::ZeroBlockCount,
            Error::AddressOverflow,
            Error::EntryArrayAtOrBelowHeader,
            Error::PrimaryTableOverlapsUsable,
            Error::UsableRangeReachesBackup,
            Error::DiskShorterThanBackup,
            Error::BackupArrayOverlapsHeader,
            Error::PartitionRange {
                index: 1,
                offset: ByteOffset::new(2),
            },
            Error::PartitionOutsideUsable {
                index: 1,
                offset: ByteOffset::new(2),
            },
            Error::PartitionsOverlap {
                first: 0,
                second: 1,
                offset: ByteOffset::new(2),
            },
            Error::DiskTooSmall {
                blocks: 1,
                needed_blocks: 68,
            },
            Error::TooManyPartitions {
                supplied_partitions: 200,
                maximum_entries: 128,
            },
        ];
        for err in &others {
            assert!(
                core::error::Error::source(err).is_none(),
                "{err:?} has a source"
            );
        }
    }
}
