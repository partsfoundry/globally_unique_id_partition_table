//! The protective master boot record (MBR) that a GUID partition table disk carries at block 0.
//!
//! Name: ratified 2026-11-20. Spelled out, with the alias `MBR` for the specification's spelling.

/// The operating system type byte that makes a record protective, `0xEE`.
#[doc(alias = "OSType")]
pub use ::master_boot_record::protective::PROTECTIVE_OPERATING_SYSTEM_TYPE;

#[cfg(doc)]
use crate::MasterBootRecordError;
use crate::{BlockSize, Error, block_size_error, is_block_size_ok};

/// Write a protective MBR for a disk of `block_count` blocks into `block`, the disk's first block,
/// and zero the rest of it. The record is [`::master_boot_record::protective::write`]'s.
///
/// The size field is 32 bits, so on a disk larger than 2 TiB (at 512-byte blocks) it cannot
/// hold the truth and the convention is `0xFFFFFFFF`. That is the one place this format admits
/// it is a fiction.
///
/// # Errors
///
/// [`Error::BlockSizeTooSmall`], [`Error::BlockSizeTooLarge`] or
/// [`Error::BlockSizeNotPowerOfTwo`] when `block` is not a block this crate accepts.
///
/// # Examples
///
/// ```
/// # use globally_unique_id_partition_table::master_boot_record;
/// let mut block = [0u8; 512];
/// master_boot_record::write(&mut block, 131_072)?;
/// assert_eq!(block[510..], [0x55, 0xAA]);
/// # Ok::<(), globally_unique_id_partition_table::Error>(())
/// ```
///
/// Name: ratified 2026-11-20.
pub fn write(block: &mut [u8], block_count: u64) -> Result<(), Error> {
    let sector = first_sector(block)?;
    ::master_boot_record::protective::write(sector, block_count);
    block[SECTOR_BYTES..].fill(0);
    Ok(())
}

/// Check the block at LBA 0 is a protective MBR for a disk of `block_count` blocks. The check is
/// [`::master_boot_record::protective::validate`]'s, and it refuses a **hybrid MBR**
/// ([`MasterBootRecordError::DuplicateRecord`]): two descriptions of one disk, maintained by two
/// different tools, silently diverging.
///
/// # Errors
///
/// [`Error::BlockSizeTooSmall`], [`Error::BlockSizeTooLarge`] or
/// [`Error::BlockSizeNotPowerOfTwo`] when `block` is not a block this crate accepts, and
/// [`Error::MasterBootRecord`] with the first problem the record has.
///
/// # Examples
///
/// ```
/// # use globally_unique_id_partition_table::master_boot_record;
/// let mut block = [0u8; 512];
/// master_boot_record::write(&mut block, 131_072)?;
/// master_boot_record::validate(&block, 131_072)?;
/// # Ok::<(), globally_unique_id_partition_table::Error>(())
/// ```
///
/// Name: ratified 2026-11-20.
pub fn validate(block: &[u8], block_count: u64) -> Result<(), Error> {
    if !is_block_size_ok(BlockSize::new(block.len())) {
        return Err(block_size_error(BlockSize::new(block.len())));
    }
    let sector = block
        .first_chunk::<SECTOR_BYTES>()
        .ok_or_else(|| block_size_error(BlockSize::new(block.len())))?;
    ::master_boot_record::protective::validate(sector, block_count).map_err(Error::MasterBootRecord)
}

/// The MBR's own fixed sector, 512 bytes by the master boot record format: the first 512 bytes of
/// the first block, whatever the logical block size the table counts in.
const SECTOR_BYTES: usize = 512;

/// The first 512 bytes of an accepted block, or the block-size refusal.
fn first_sector(block: &mut [u8]) -> Result<&mut [u8; SECTOR_BYTES], Error> {
    let len = block.len();
    if !is_block_size_ok(BlockSize::new(len)) {
        return Err(block_size_error(BlockSize::new(len)));
    }
    block
        .first_chunk_mut::<SECTOR_BYTES>()
        .ok_or_else(|| block_size_error(BlockSize::new(len)))
}
