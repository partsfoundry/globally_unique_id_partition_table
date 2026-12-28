//! **The globally unique ID (GUID) partition table**, the GPT (Guid Partition Table):
//! reading one, writing one, and refusing a bad one.
//!
//! The disk format of the Unified Extensible Firmware Interface (UEFI) 2.10 section 5.3, not the
//! language models, for partitioning and formatting a real drive. No I/O, no allocation, no
//! `unsafe`: it takes bytes the caller read and returns bytes to place, so its tests run on the
//! host against real disks. [`header::Header::decode`] judges one block, [`entry::Entry::decode`]
//! judges nothing, [`PartitionTable::parse`] holds every geometry rule, `check_backup` compares the
//! two copies, and every failure is an error. [`span`] says where to read.
//!
//! The reader enforces the header's reserved tail (a non-zero byte after the header refuses the
//! table) and tolerates a non-zero tail on an entry and non-zero reserved attribute bits, though
//! UEFI says those "must be zero" too: the header's tail protects the meaning of its CRC, and
//! nothing this crate reads depends on the others.
//!
//! A GUID here is a [`uuid::Uuid`], re-exported as [`uuid`] so a caller needs no second dependency
//! to name one. It is an opaque sixteen-byte identifier: the crate neither checks nor generates a
//! version or a variant, and it adds only the on-disk byte order ([`guid::from_disk`] and
//! [`guid::to_disk`]).
//!
//! # Examples
//!
//! ```
//! use globally_unique_id_partition_table::PartitionTable;
//! use globally_unique_id_partition_table::testing::sample_disk;
//!
//! let disk = sample_disk();
//! let table = PartitionTable::parse(&disk[512..1024], &disk[1024..1024 + 16384])?;
//! for (index, partition) in table.partitions() {
//!     println!("{}: {} blocks", index + 1, partition.blocks()?);
//! }
//! # Ok::<(), Box<dyn core::error::Error>>(())
//! ```

//! Name: ratified 2026-12-03. "GUID partition table" and "globally unique ID" are both
//! spoken, so the name expands all the way, with `id` spelled `id`. Refused `gpt` and
//! `guid_partition_table`. Known cost: datasheets and error messages say `gpt`, so grepping the
//! printed word will not find this identifier. UEFI's own vocabulary (`GPT`, the GPT header) keeps
//! its spelling.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod crc;
pub mod entry;
pub mod guid;
pub mod header;
pub mod span;

use crc::crc32;
pub use entry::Entry;
pub use header::Header;
pub use uuid;
use uuid::Uuid;

/// A logical block address (LBA) on a GPT disk: a block index, not a byte offset.
///
/// The wrapper keeps a block address from being passed where a byte offset, byte length or block
/// size is expected.
///
/// # Examples
///
/// ```
/// use globally_unique_id_partition_table::LogicalBlockAddress;
/// let lba = LogicalBlockAddress::new(2048);
/// assert_eq!(lba.get(), 2048);
/// ```
///
/// Name: ratified 2026-12-28.
#[doc(alias = "LBA")]
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LogicalBlockAddress(u64);

impl LogicalBlockAddress {
    /// A logical block address named by its block number.
    ///
    /// Name: ratified 2026-12-28.
    pub const fn new(logical_block_address: u64) -> Self {
        Self(logical_block_address)
    }

    /// The block number this address names.
    ///
    /// Name: ratified 2026-12-28.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A block size in bytes: a table's logical block size or a device's transfer block size.
///
/// The wrapper does not judge whether the value is an accepted GPT block size;
/// [`is_block_size_ok`] does.
///
/// # Examples
///
/// ```
/// use globally_unique_id_partition_table::BlockSize;
/// let size = BlockSize::new(512);
/// assert_eq!(size.size_bytes(), 512);
/// ```
///
/// Name: ratified 2026-12-28.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct BlockSize(usize);

impl BlockSize {
    /// A block size in bytes.
    ///
    /// Name: ratified 2026-12-28.
    pub const fn new(size_bytes: usize) -> Self {
        Self(size_bytes)
    }

    /// The size in bytes.
    ///
    /// Name: ratified 2026-12-28.
    pub const fn size_bytes(self) -> usize {
        self.0
    }
}

/// A byte offset, from the start of the disk unless the item that carries it says otherwise.
///
/// Kept apart from [`ByteLength`] and [`LogicalBlockAddress`] so that adjacent byte coordinates
/// cannot be swapped silently.
///
/// # Examples
///
/// ```
/// use globally_unique_id_partition_table::ByteOffset;
/// let offset = ByteOffset::new(512);
/// assert_eq!(offset.offset_bytes(), 512);
/// ```
///
/// Name: ratified 2026-12-28.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ByteOffset(u64);

impl ByteOffset {
    /// A byte offset of `offset_bytes` bytes.
    ///
    /// Name: ratified 2026-12-28.
    pub const fn new(offset_bytes: u64) -> Self {
        Self(offset_bytes)
    }

    /// The offset in bytes.
    ///
    /// Name: ratified 2026-12-28.
    pub const fn offset_bytes(self) -> u64 {
        self.0
    }
}

/// A length in bytes on a disk.
///
/// Kept apart from [`ByteOffset`] and [`BlockSize`] so that adjacent byte coordinates cannot be
/// swapped silently.
///
/// # Examples
///
/// ```
/// use globally_unique_id_partition_table::ByteLength;
/// let length = ByteLength::new(16384);
/// assert_eq!(length.length_bytes(), 16384);
/// ```
///
/// Name: ratified 2026-12-28.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ByteLength(u64);

impl ByteLength {
    /// A length in bytes.
    ///
    /// Name: ratified 2026-12-28.
    pub const fn new(length_bytes: u64) -> Self {
        Self(length_bytes)
    }

    /// The length in bytes.
    ///
    /// Name: ratified 2026-12-28.
    pub const fn length_bytes(self) -> u64 {
        self.0
    }
}

/// The smallest logical block a GPT disk can have, and what almost every disk reports.
///
/// Name: ratified 2026-11-20.
pub const MINIMUM_BLOCK_BYTES: usize = 512;

/// The largest logical block this crate handles. 4096 is what a native-4K drive reports, and the
/// header still occupies exactly one block, so the only thing that changes is the LBA arithmetic.
///
/// Name: ratified 2026-11-20.
pub const MAXIMUM_BLOCK_BYTES: usize = 4096;

/// The primary header always lives at LBA 1, immediately after the protective master boot record
/// (MBR). Not a convention: the spec fixes it, because it is the one address a reader can know
/// before it has read anything.
///
/// Name: ratified 2026-11-20.
pub const PRIMARY_HEADER_LOGICAL_BLOCK_ADDRESS: LogicalBlockAddress = LogicalBlockAddress::new(1);

/// Entries in a table written by [`PartitionTable::create`] with a
/// [`ENTRY_ARRAY_BYTES`]-sized buffer, and what every tool in the world writes.
pub const DEFAULT_ENTRY_COUNT: u32 = 128;

/// 16 KiB: `DEFAULT_ENTRY_COUNT * entry::ENTRY_BYTES`, and the minimum array size UEFI 2.10 section
/// 5.3.3 requires of a *conformant writer*.
///
/// [`PartitionTable::create`] will build a smaller array if handed a
/// smaller buffer, and [`PartitionTable::parse`] will read one, because
/// refusing a table we can read perfectly well would be the wrong kind of strict. Anything writing
/// a real disk should pass a buffer of exactly this size.
pub const ENTRY_ARRAY_BYTES: usize = DEFAULT_ENTRY_COUNT as usize * entry::ENTRY_BYTES;

/// True if `logical_block_size_bytes` is a logical block size this crate accepts: a power of two
/// from [`MINIMUM_BLOCK_BYTES`] to [`MAXIMUM_BLOCK_BYTES`].
///
/// The parse, check and write functions take the block itself and use its length as the block
/// size, while [`PartitionTable::create`] takes the logical block size its table counts in.
///
/// # Examples
///
/// ```
/// use globally_unique_id_partition_table::{BlockSize, is_block_size_ok};
/// assert!(is_block_size_ok(BlockSize::new(512)));
/// assert!(!is_block_size_ok(BlockSize::new(1000)));
/// ```
pub const fn is_block_size_ok(logical_block_size_bytes: BlockSize) -> bool {
    let size = logical_block_size_bytes.size_bytes();
    size >= MINIMUM_BLOCK_BYTES && size <= MAXIMUM_BLOCK_BYTES && size.is_power_of_two()
}

/// The refusal for a block size [`is_block_size_ok`] rejects: under the minimum, over the maximum,
/// or not a power of two.
pub(crate) fn block_size_error(size_bytes: BlockSize) -> Error {
    let size = size_bytes.size_bytes();
    if size < MINIMUM_BLOCK_BYTES {
        Error::BlockSizeTooSmall { size_bytes }
    } else if size > MAXIMUM_BLOCK_BYTES {
        Error::BlockSizeTooLarge { size_bytes }
    } else {
        Error::BlockSizeNotPowerOfTwo { size_bytes }
    }
}

/// The protective MBR at LBA 0: one classic MBR record of type `0xEE` covering the whole disk, so
/// a tool that predates GPT sees a disk entirely spoken for and does not offer to initialize it.
/// The record and its check are [`::master_boot_record::protective`]'s; this module fits them to a
/// block of any accepted size.
///
/// Name: ratified 2026-11-20.
#[doc(alias = "MBR")]
pub mod master_boot_record;

/// Sample tables, for this crate's own doc examples and for anything downstream that wants a GPT
/// without a disk.
///
/// Not behind `#[cfg(test)]`: rustdoc examples compile against the public API, so a helper only the
/// tests can see is a helper the documentation cannot use.
pub mod testing;

// Machine-checked proofs (Kani), behind `#[cfg(kani)]`, which only `cargo kani` sets. Where a domain is small enough to count, the tests count it exhaustively: every single-byte
// corruption of a real header block (tests/real_disks.rs) and of a small table (tests/table.rs).
// The harnesses quantify over the table itself, and over all 2^1024 entries and 2^128 GUIDs.
#[cfg(kani)]
mod verification;

mod error;
mod table;

pub use error::{
    BackupMismatchError, DiskSizeError, EntryNameBufferError, EntryNameError, EntryRangeError,
    Error, MasterBootRecordError, SpanError,
};
pub use table::PartitionTable;
