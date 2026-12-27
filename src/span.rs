//! **Where to read**: a byte range of a disk, restated in the transfer unit a block device
//! actually moves.
//!
//! Still no I/O. A GPT counts in the logical blocks of its disk, 512 bytes each on most disks and up
//! to 4096 (primary header at LBA 1, entry array at LBA 2, backup header at the last LBA), and a
//! block device may move one 4096-byte block per request (its block size). A wrong offset reads
//! plausible wrong bytes and the CRC blames a good table, so this is one tested function.
//!
//! ```
//! # use globally_unique_id_partition_table::SpanError;
//! # use globally_unique_id_partition_table::span::Span;
//! // The primary header: LBA 1 of a 512-byte-block disk, fetched 4096 bytes at a time.
//! let s = Span::covering(512, 512, 4096)?;
//! assert_eq!((s.first_block(), s.blocks(), s.offset()), (0, 1, 512));
//!
//! // The whole 16 KiB entry array, starting at LBA 2: five transfer blocks, and the bytes we
//! // want begin 1024 into the first of them.
//! let s = Span::covering(2 * 512, 16384, 4096)?;
//! assert_eq!((s.first_block(), s.blocks(), s.offset()), (0, 5, 1024));
//! # Ok::<(), SpanError>(())
//! ```

use crate::SpanError;

/// A run of consecutive transfer blocks that contains a wanted byte range, plus where the range
/// starts inside it.
///
/// The contract, and the only two things a caller needs: read [`Span::blocks`] blocks starting at
/// [`Span::first_block`] into one buffer, and the bytes asked for are at [`Span::offset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    first_block: u64,
    blocks: u64,
    offset: usize,
}

impl Span {
    /// The first transfer block to read.
    ///
    /// Name: ratified 2026-12-27.
    pub const fn first_block(&self) -> u64 {
        self.first_block
    }

    /// How many consecutive transfer blocks to read.
    ///
    /// Name: ratified 2026-12-27.
    pub const fn blocks(&self) -> u64 {
        self.blocks
    }

    /// Where the wanted range begins inside the buffer those blocks fill.
    ///
    /// Name: ratified 2026-12-27.
    pub const fn offset(&self) -> usize {
        self.offset
    }

    /// The blocks covering `length_bytes` bytes at `offset_bytes`, when the device moves
    /// `transfer_size_bytes` bytes at a time.
    ///
    /// Refusing rather than saturating keeps a caller from believing a shorter read than it asked
    /// for.
    ///
    /// # Errors
    ///
    /// [`SpanError::ZeroTransferSize`] when `transfer_size_bytes` is zero,
    /// [`SpanError::ZeroLength`] when `length_bytes` is zero, [`SpanError::RangeOverflow`] when
    /// the last wanted byte is past the end of a `u64`, [`SpanError::BlockOverflow`] when the run
    /// of blocks is past the end of a `u64`, and [`SpanError::OffsetPastUsize`] when the offset
    /// does not fit this host's `usize`.
    ///
    /// # Examples
    ///
    /// ```
    /// use globally_unique_id_partition_table::SpanError;
    /// use globally_unique_id_partition_table::span::Span;
    /// let span = Span::covering(2 * 512, 16384, 4096)?;
    /// assert_eq!((span.first_block(), span.blocks(), span.offset()), (0, 5, 1024));
    /// # Ok::<(), SpanError>(())
    /// ```
    pub const fn covering(
        offset_bytes: u64,
        length_bytes: u64,
        transfer_size_bytes: u64,
    ) -> Result<Span, SpanError> {
        if transfer_size_bytes == 0 {
            return Err(SpanError::ZeroTransferSize);
        }
        if length_bytes == 0 {
            return Err(SpanError::ZeroLength);
        }
        let first_block = offset_bytes / transfer_size_bytes;
        let offset = offset_bytes % transfer_size_bytes;
        // The last byte wanted, relative to the start of `first_block`.
        let Some(last) = offset.checked_add(length_bytes - 1) else {
            return Err(SpanError::RangeOverflow);
        };
        let blocks = last / transfer_size_bytes + 1;
        // The read must still name a block: `first_block + blocks` is the one past the end.
        if first_block.checked_add(blocks).is_none() {
            return Err(SpanError::BlockOverflow);
        }
        // A 32-bit host cannot hold an offset past `usize::MAX`; refuse rather than truncate.
        if offset > usize::MAX as u64 {
            return Err(SpanError::OffsetPastUsize);
        }
        Ok(Span {
            first_block,
            blocks,
            offset: offset as usize,
        })
    }

    /// How many bytes the buffer must hold: `blocks * transfer_size_bytes`.
    ///
    /// Name: ratified 2026-12-27.
    ///
    /// # Errors
    ///
    /// [`SpanError::ZeroTransferSize`] when `transfer_size_bytes` is zero,
    /// [`SpanError::BufferOverflow`] when the multiplication overflows a `u64`, and
    /// [`SpanError::BufferTooLarge`] on a 32-bit host when the answer does not fit a `usize`.
    ///
    /// # Examples
    ///
    /// ```
    /// use globally_unique_id_partition_table::SpanError;
    /// use globally_unique_id_partition_table::span::Span;
    /// let span = Span::covering(2 * 512, 16384, 4096)?;
    /// assert_eq!(span.buffer_size_bytes(4096)?, 20480);
    /// # Ok::<(), SpanError>(())
    /// ```
    pub const fn buffer_size_bytes(&self, transfer_size_bytes: u64) -> Result<usize, SpanError> {
        if transfer_size_bytes == 0 {
            return Err(SpanError::ZeroTransferSize);
        }
        match self.blocks.checked_mul(transfer_size_bytes) {
            Some(n) if n <= usize::MAX as u64 => Ok(n as usize),
            Some(_) => Err(SpanError::BufferTooLarge),
            None => Err(SpanError::BufferOverflow),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three reads a GPT reader makes on a typical test disk: a 64 MiB disk, 512-byte logical
    /// blocks, fetched in 4096-byte filesystem blocks.
    #[test]
    fn the_three_reads_a_partition_table_reader_makes() {
        const T: u64 = 4096;
        const BLOCKS: u64 = 131_072; // 64 MiB of 512-byte blocks

        // The protective MBR and the primary header both live in transfer block 0.
        let s = Span::covering(0, 512, T).unwrap();
        assert_eq!((s.first_block(), s.blocks(), s.offset()), (0, 1, 0));
        let s = Span::covering(512, 512, T).unwrap();
        assert_eq!((s.first_block(), s.blocks(), s.offset()), (0, 1, 512));

        // The primary entry array: LBA 2, 16 KiB. It starts 1024 bytes into block 0 and ends
        // 17408 bytes in, so five blocks (20480 bytes) cover it.
        let array = Span::covering(2 * 512, 16384, T).unwrap();
        assert_eq!(
            (array.first_block(), array.blocks(), array.offset()),
            (0, 5, 1024)
        );
        assert_eq!(array.buffer_size_bytes(T), Ok(20480));

        // The backup half: 33 logical blocks (array and header) ending on the disk's last block,
        // which does not begin on a transfer boundary.
        let backup = Span::covering((BLOCKS - 33) * 512, 33 * 512, T).unwrap();
        assert_eq!(backup.first_block(), (BLOCKS - 33) * 512 / T);
        assert_eq!(backup.offset(), ((BLOCKS - 33) * 512 % T) as usize);
        // The last byte of the disk is inside the run.
        let end = (backup.first_block() + backup.blocks()) * T;
        assert!(end >= BLOCKS * 512, "{end} must reach the end of the disk");
    }

    /// The property that matters, stated as a property: the run starts at or before the range and
    /// ends at or after it, and `offset` lands on the first wanted byte.
    #[test]
    fn a_span_always_contains_what_was_asked_for() {
        for transfer_size_bytes in [512u64, 1024, 4096] {
            for byte_offset in [0u64, 1, 511, 512, 4095, 4096, 4097, 1 << 20, (1 << 20) + 7] {
                for len in [1u64, 2, 511, 512, 513, 4096, 16384, 16896] {
                    let s = Span::covering(byte_offset, len, transfer_size_bytes).unwrap();
                    let start = s.first_block() * transfer_size_bytes;
                    let end = start + s.blocks() * transfer_size_bytes;
                    assert!(start <= byte_offset, "{s:?} starts after the range");
                    assert!(end >= byte_offset + len, "{s:?} ends before the range");
                    assert_eq!(
                        start + s.offset() as u64,
                        byte_offset,
                        "{s:?} mislocates it"
                    );
                    // And it is not wasteful: dropping the last block would lose bytes.
                    assert!(
                        end - transfer_size_bytes < byte_offset + len,
                        "{s:?} reads a spare block"
                    );
                }
            }
        }
    }

    #[test]
    fn the_refusals() {
        assert_eq!(
            Span::covering(0, 512, 0),
            Err(SpanError::ZeroTransferSize),
            "a zero transfer unit"
        );
        assert_eq!(
            Span::covering(0, 0, 4096),
            Err(SpanError::ZeroLength),
            "a zero-length read"
        );
        assert_eq!(
            Span::covering(u64::MAX, u64::MAX, 4096),
            Err(SpanError::RangeOverflow),
            "a range that leaves the disk's address space",
        );
        // A read of the very last byte a u64 can name is still fine.
        assert!(Span::covering(u64::MAX, 1, 4096).is_ok());
        assert_eq!(
            Span::covering(0, 1, 0).unwrap_err(),
            SpanError::ZeroTransferSize
        );
    }
}
