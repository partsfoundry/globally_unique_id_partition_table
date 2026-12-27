//! **A parsed and checked GUID partition table**: the header and entry array a caller supplies,
//! checked against each other and against the backup before anything is trusted.
//!
//! Name: ratified 2026-11-20.

use super::*;

/// A parsed or freshly built GUID Partition Table.
///
/// Borrows the entry array rather than copying it: 16 KiB is too much to move around a kernel, and
/// the caller already has the bytes.
///
/// Name: ratified 2026-11-20.
#[derive(Clone, Copy)]
pub struct PartitionTable<'a> {
    header: Header,
    /// Exactly `entry_count * entry_size_bytes` bytes, the span the array CRC covers. Trimmed on the way
    /// in so nothing downstream has to remember to.
    entries: &'a [u8],
    logical_block_size_bytes: BlockSize,
}

/// The header, the block size and how many entries are in use: the 16 KiB array stays out of a
/// `{:?}`, which would otherwise fill a console or a kernel log.
impl core::fmt::Debug for PartitionTable<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PartitionTable")
            .field("header", &self.header)
            .field(
                "logical_block_size_bytes",
                &self.logical_block_size_bytes.size_bytes(),
            )
            .field("used_entries", &self.partitions().count())
            .finish_non_exhaustive()
    }
}

impl<'a> PartitionTable<'a> {
    /// Parse a primary GPT.
    ///
    /// `header_block` is the block read from LBA 1, and its length is the logical block size.
    /// `entry_array` is read from the header's `PartitionEntryLBA` and may run past the array. That
    /// field is not always block 2: [`Header::decode`] the block from LBA 1 first, read
    /// [`Header::entry_array_logical_block_address`] and as many blocks as the array needs, then call `parse`.
    /// Bytes read from the wrong block fail as [`Error::EntryArrayCrc`] or
    /// [`Error::PrimaryTableOverlapsUsable`].
    ///
    /// `parse` takes the disk's size from the header (`alternate_logical_block_address + 1`) and never sees the
    /// device. After it succeeds a caller runs three more checks: [`Self::check_disk_size`]
    /// against the device, [`Self::check_backup`] against the last block, and
    /// [`Self::check_protective_master_boot_record`] against LBA 0.
    ///
    /// Refuses a bad header ([`Header::decode`]), a bad array CRC, a table that intrudes on the
    /// usable range, a used partition outside it, and two partitions that overlap. The backup is
    /// a second read, left to [`PartitionTable::check_backup`].
    ///
    /// # Errors
    ///
    /// [`Error::BlockSizeTooSmall`], [`Error::BlockSizeTooLarge`], [`Error::BlockSizeNotPowerOfTwo`], [`Error::Signature`], [`Error::Revision`], [`Error::HeaderSizeTooSmall`], [`Error::HeaderSizePastBlock`], [`Error::ReservedNotZero`], [`Error::BlockTailNotZero`], [`Error::HeaderCrc`], [`Error::NotPrimary`], [`Error::EntrySizeTooSmall`], [`Error::EntrySizeNotMultipleOfEight`], [`Error::ZeroEntryCount`], [`Error::EntryCountOverflow`], [`Error::EntryArrayTruncated`], [`Error::EntryArrayCrc`], [`Error::UsableRange`], [`Error::AddressOverflow`], [`Error::EntryArrayAtOrBelowHeader`], [`Error::PrimaryTableOverlapsUsable`], [`Error::DiskShorterThanBackup`], [`Error::UsableRangeReachesBackup`], [`Error::PartitionRange`], [`Error::PartitionOutsideUsable`] and [`Error::PartitionsOverlap`].
    ///
    /// # Examples
    ///
    /// ```
    /// # use globally_unique_id_partition_table::{PartitionTable, guid::types};
    /// # let disk = globally_unique_id_partition_table::testing::sample_disk();
    /// let table = PartitionTable::parse(&disk[512..1024], &disk[1024..1024 + 16384])?;
    /// for (index, part) in table.partitions() {
    ///     let mut label = [0u8; 4 * globally_unique_id_partition_table::entry::NAME_UNITS];
    ///     let n = part.name_utf8(&mut label)?;
    ///     println!("{}: {} blocks of {}, {:?}", index + 1, part.blocks()?, types::name(part.type_guid()).unwrap_or("unknown"), core::str::from_utf8(&label[..n])?);
    /// }
    /// # Ok::<(), Box<dyn core::error::Error>>(())
    /// ```
    pub fn parse(header_block: &[u8], entry_array: &'a [u8]) -> Result<PartitionTable<'a>, Error> {
        let logical_block_size_bytes = BlockSize::new(header_block.len());
        let header = Header::decode(header_block)?;

        if header.my_logical_block_address != PRIMARY_HEADER_LOGICAL_BLOCK_ADDRESS {
            return Err(Error::NotPrimary {
                my_logical_block_address: header.my_logical_block_address,
            });
        }

        Self::checked(header, entry_array, logical_block_size_bytes)
    }

    /// Parse the backup GPT of a disk whose primary is damaged, as UEFI 2.10 section 5.3.2
    /// requires a reader to be able to.
    ///
    /// `backup_block` is the last block of the disk, `backup_entries` is read from the backup
    /// header's `PartitionEntryLBA`, and `block_count` is the device's size. The header must say
    /// it lives at the last block and points back at LBA 1, and its array must lie after the last
    /// usable block and end before it. The table returned is normalized to the primary's
    /// orientation (`MyLBA` 1, `AlternateLBA` the last block, the array at block 2), so
    /// [`Self::write_primary_header`] and [`Self::entry_array`] restore the primary, and
    /// [`Self::check_backup`] against the real primary says whether a restore is needed. The
    /// normalization assumes the primary array sits at block 2, which every tool writes and the
    /// specification does not require.
    ///
    /// # Errors
    ///
    /// [`Error::BlockSizeTooSmall`], [`Error::BlockSizeTooLarge`], [`Error::BlockSizeNotPowerOfTwo`], [`Error::Signature`], [`Error::Revision`], [`Error::HeaderSizeTooSmall`], [`Error::HeaderSizePastBlock`], [`Error::ReservedNotZero`], [`Error::BlockTailNotZero`], [`Error::HeaderCrc`], [`Error::NotBackup`], [`Error::Backup`], [`Error::ZeroBlockCount`], [`Error::EntrySizeTooSmall`], [`Error::EntrySizeNotMultipleOfEight`], [`Error::ZeroEntryCount`], [`Error::EntryCountOverflow`], [`Error::EntryArrayTruncated`], [`Error::EntryArrayCrc`], [`Error::UsableRangeReachesBackup`], [`Error::BackupArrayOverlapsHeader`], [`Error::AddressOverflow`], [`Error::UsableRange`], [`Error::PrimaryTableOverlapsUsable`], [`Error::DiskShorterThanBackup`], [`Error::PartitionRange`], [`Error::PartitionOutsideUsable`] and [`Error::PartitionsOverlap`].
    ///
    /// # Examples
    ///
    /// ```
    /// # use globally_unique_id_partition_table::{
    /// #     BlockSize, ENTRY_ARRAY_BYTES, PartitionTable, uuid::Uuid,
    /// # };
    /// let mut array = [0u8; ENTRY_ARRAY_BYTES];
    /// let table = PartitionTable::create(
    ///     Uuid::nil(),
    ///     BlockSize::new(512),
    ///     131_072,
    ///     &[],
    ///     &mut array,
    /// )?;
    /// let mut backup = [0u8; 512];
    /// table.write_backup_header(&mut backup)?;
    /// let restored = PartitionTable::parse_backup(&backup, table.entry_array(), 131_072)?;
    /// assert_eq!(restored.block_count(), 131_072);
    /// # Ok::<(), globally_unique_id_partition_table::Error>(())
    /// ```
    ///
    /// Name: ratified 2026-11-20.
    pub fn parse_backup(
        backup_block: &[u8],
        backup_entries: &'a [u8],
        block_count: u64,
    ) -> Result<PartitionTable<'a>, Error> {
        let logical_block_size_bytes = BlockSize::new(backup_block.len());
        let backup = Header::decode(backup_block)?;
        let last = block_count.checked_sub(1).ok_or(Error::ZeroBlockCount)?;
        if backup.my_logical_block_address != LogicalBlockAddress::new(last) {
            return Err(Error::NotBackup {
                claimed_block: backup.my_logical_block_address,
            });
        }
        if backup.alternate_logical_block_address != PRIMARY_HEADER_LOGICAL_BLOCK_ADDRESS {
            return Err(Error::Backup(
                BackupMismatchError::AlternateLogicalBlockAddress,
            ));
        }
        check_entry_array(&backup, backup_entries)?;
        let array_blocks = array_blocks(&backup, logical_block_size_bytes)?;
        let array_end = backup
            .entry_array_logical_block_address
            .logical_block_address()
            .checked_add(array_blocks)
            .ok_or(Error::AddressOverflow)?;
        if backup.entry_array_logical_block_address <= backup.last_usable_logical_block_address {
            return Err(Error::UsableRangeReachesBackup);
        }
        if array_end > backup.my_logical_block_address.logical_block_address() {
            return Err(Error::BackupArrayOverlapsHeader);
        }
        Self::checked(
            primary_from_backup(backup, last),
            backup_entries,
            logical_block_size_bytes,
        )
    }

    /// The geometry and partition rules every table meets, whichever copy it was read from.
    pub(crate) fn checked(
        header: Header,
        entry_array: &'a [u8],
        logical_block_size_bytes: BlockSize,
    ) -> Result<PartitionTable<'a>, Error> {
        let entries = check_entry_array(&header, entry_array)?;
        let array_blocks = array_blocks(&header, logical_block_size_bytes)?;

        // The disk's size, as the primary header understands it: the backup header is on the last
        // block, so there is one more block than its address.
        let block_count = header
            .alternate_logical_block_address
            .logical_block_address()
            .checked_add(1)
            .ok_or(Error::AddressOverflow)?;

        if header.first_usable_logical_block_address > header.last_usable_logical_block_address {
            return Err(Error::UsableRange {
                first: header.first_usable_logical_block_address,
                last: header.last_usable_logical_block_address,
            });
        }
        // The primary table (MBR, header, array) must end before the usable range starts, and the
        // usable range must end before the backup array starts. Written as additions on the low
        // side and subtractions guarded by comparison on the high side, because a hostile header
        // can put any u64 in any of these fields.
        let primary_end = header
            .entry_array_logical_block_address
            .logical_block_address()
            .checked_add(array_blocks)
            .ok_or(Error::AddressOverflow)?;
        let backup_reserved = array_blocks.checked_add(1).ok_or(Error::AddressOverflow)?;
        if header.entry_array_logical_block_address <= PRIMARY_HEADER_LOGICAL_BLOCK_ADDRESS {
            return Err(Error::EntryArrayAtOrBelowHeader);
        }
        if primary_end
            > header
                .first_usable_logical_block_address
                .logical_block_address()
        {
            return Err(Error::PrimaryTableOverlapsUsable);
        }
        if block_count < backup_reserved {
            return Err(Error::DiskShorterThanBackup);
        }
        // `>=`, not `>`: `block_count - backup_reserved` IS the backup array's first block (what
        // `backup_entry_array_logical_block_address` computes), so equality puts a usable block inside the backup array.
        if header
            .last_usable_logical_block_address
            .logical_block_address()
            >= block_count - backup_reserved
        {
            return Err(Error::UsableRangeReachesBackup);
        }

        check_partitions(entries, header.entry_size_bytes as usize, &header)?;

        Ok(PartitionTable {
            header,
            entries,
            logical_block_size_bytes,
        })
    }

    /// Build a new table.
    ///
    /// `entry_array` must be a whole number of entries, and its size sets
    /// `NumberOfPartitionEntries`: pass `[0u8; `[`ENTRY_ARRAY_BYTES`]`]` for the usual 128. It is
    /// overwritten completely, so no entry of a previous table comes back. The partitions are
    /// checked as [`PartitionTable::parse`] checks a disk's, and placing
    /// them (the 1 MiB alignment convention included) is the caller's policy.
    ///
    /// # Errors
    ///
    /// [`Error::BlockSizeTooSmall`], [`Error::BlockSizeTooLarge`], [`Error::BlockSizeNotPowerOfTwo`], [`Error::EntryArrayTooShort`], [`Error::EntryArrayNotWholeEntry`], [`Error::EntryArrayTooManyEntries`], [`Error::TooManyPartitions`], [`Error::DiskTooSmall`], [`Error::PartitionRange`], [`Error::PartitionOutsideUsable`] and [`Error::PartitionsOverlap`].
    ///
    /// # Examples
    ///
    /// ```
    /// # use globally_unique_id_partition_table::{
    /// #     BlockSize, Entry, LogicalBlockAddress, PartitionTable,
    /// # };
    /// # use globally_unique_id_partition_table::guid::types;
    /// # use uuid::Uuid;
    /// # let disk_guid = Uuid::nil();
    /// # let part_guid = Uuid::nil();
    /// let mut array = [0u8; globally_unique_id_partition_table::ENTRY_ARRAY_BYTES];
    /// let table = PartitionTable::create(
    ///     disk_guid,
    ///     BlockSize::new(512),
    ///     131_072, // a 64 MiB disk
    ///     &[Entry::new(
    ///         types::LINUX_FILESYSTEM,
    ///         part_guid,
    ///         LogicalBlockAddress::new(2048),
    ///         LogicalBlockAddress::new(131_038),
    ///     )
    ///     .with_name("data")?],
    ///     &mut array,
    /// )?;
    ///
    /// let mut block = [0u8; 512];
    /// table.write_protective_master_boot_record(&mut block)?; // to LBA 0
    /// table.write_primary_header(&mut block)?; // to LBA 1
    /// table.write_backup_header(&mut block)?;  // to table.backup_header_logical_block_address()
    /// let bytes = table.entry_array();          // to LBA 2 and to table.backup_entry_array_logical_block_address()
    /// # Ok::<(), Box<dyn core::error::Error>>(())
    /// ```
    pub fn create(
        disk_guid: Uuid,
        logical_block_size_bytes: BlockSize,
        block_count: u64,
        partitions: &[Entry],
        entry_array: &'a mut [u8],
    ) -> Result<PartitionTable<'a>, Error> {
        if !is_block_size_ok(logical_block_size_bytes) {
            return Err(block_size_error(logical_block_size_bytes));
        }
        let supplied_length_bytes = entry_array.len();
        if supplied_length_bytes < entry::ENTRY_BYTES {
            return Err(Error::EntryArrayTooShort {
                supplied_length_bytes,
            });
        }
        if !supplied_length_bytes.is_multiple_of(entry::ENTRY_BYTES) {
            return Err(Error::EntryArrayNotWholeEntry {
                supplied_length_bytes,
            });
        }
        let entry_count =
            u32::try_from(supplied_length_bytes / entry::ENTRY_BYTES).map_err(|_| {
                Error::EntryArrayTooManyEntries {
                    supplied_length_bytes,
                }
            })?;
        if partitions.len() > entry_count as usize {
            return Err(Error::TooManyPartitions {
                supplied_partitions: partitions.len(),
                maximum_entries: entry_count,
            });
        }

        let block_size_bytes = logical_block_size_bytes.size_bytes() as u64;
        let array_bytes = entry_array.len() as u64;
        let array_blocks = array_bytes.div_ceil(block_size_bytes);
        // LBA 0 is the protective MBR, LBA 1 the header, then the array; the backup is the array
        // again and then the header, at the very end. Everything between is usable.
        let first_usable =
            PRIMARY_HEADER_LOGICAL_BLOCK_ADDRESS.logical_block_address() + 1 + array_blocks;
        // The smallest disk this table fits on: the primary table, one usable block, the backup
        // array and the backup header.
        let need = first_usable + array_blocks + 2;
        if block_count < need {
            return Err(Error::DiskTooSmall {
                blocks: block_count,
                needed_blocks: need,
            });
        }
        let last_usable = block_count - array_blocks - 2;

        entry_array.fill(0);
        for (i, part) in partitions.iter().enumerate() {
            entry_array[i * entry::ENTRY_BYTES..(i + 1) * entry::ENTRY_BYTES]
                .copy_from_slice(&part.encode());
        }

        let header = Header {
            my_logical_block_address: PRIMARY_HEADER_LOGICAL_BLOCK_ADDRESS,
            alternate_logical_block_address: LogicalBlockAddress::new(block_count - 1),
            first_usable_logical_block_address: LogicalBlockAddress::new(first_usable),
            last_usable_logical_block_address: LogicalBlockAddress::new(last_usable),
            disk_guid,
            entry_array_logical_block_address: LogicalBlockAddress::new(
                PRIMARY_HEADER_LOGICAL_BLOCK_ADDRESS.logical_block_address() + 1,
            ),
            entry_count,
            entry_size_bytes: entry::ENTRY_BYTES_U32,
            entry_array_crc: crc32(entry_array),
        };

        check_partitions(entry_array, entry::ENTRY_BYTES, &header)?;

        Ok(PartitionTable {
            header,
            entries: entry_array,
            logical_block_size_bytes,
        })
    }

    /// Check the backup copy against this one.
    ///
    /// `backup_block` is the last block of the disk; `backup_entries` is read from
    /// [`PartitionTable::backup_entry_array_logical_block_address`]. Every field the two headers
    /// must share is compared, and the two arrays are compared by CRC.
    ///
    /// This is stricter than UEFI 2.10 section 5.3.1, which lets the backup array sit anywhere after
    /// the last usable block and before the backup header: here it must end exactly at the backup
    /// header, which is where every tool this crate was tested against writes it.
    ///
    /// The CRC is what the format itself binds a header to its array with, so arrays that CRC
    /// alike and differ would be a CRC-32 collision; and the caller need not hold both 16 KiB
    /// arrays at once.
    ///
    /// # Errors
    ///
    /// [`Error::BlockSizeMismatch`] when `backup_block` is not the table's logical block size,
    /// [`Error::Signature`], [`Error::Revision`], [`Error::HeaderSizeTooSmall`],
    /// [`Error::HeaderSizePastBlock`], [`Error::ReservedNotZero`],
    /// [`Error::BlockTailNotZero`] and [`Error::HeaderCrc`] from [`Header::decode`],
    /// [`Error::Backup`] with the first field that differs, and
    /// [`Error::EntrySizeTooSmall`], [`Error::EntrySizeNotMultipleOfEight`],
    /// [`Error::ZeroEntryCount`], [`Error::EntryCountOverflow`],
    /// [`Error::EntryArrayTruncated`] and [`Error::EntryArrayCrc`] from the entry-array check.
    ///
    /// # Examples
    ///
    /// ```
    /// # use globally_unique_id_partition_table::{BlockSize, ENTRY_ARRAY_BYTES, PartitionTable};
    /// # use globally_unique_id_partition_table::uuid::Uuid;
    /// let mut array = [0u8; ENTRY_ARRAY_BYTES];
    /// let table = PartitionTable::create(
    ///     Uuid::nil(),
    ///     BlockSize::new(512),
    ///     131_072,
    ///     &[],
    ///     &mut array,
    /// )?;
    /// let mut backup = [0u8; 512];
    /// table.write_backup_header(&mut backup)?;
    /// table.check_backup(&backup, table.entry_array())?;
    /// # Ok::<(), globally_unique_id_partition_table::Error>(())
    /// ```
    pub fn check_backup(&self, backup_block: &[u8], backup_entries: &[u8]) -> Result<(), Error> {
        if backup_block.len() != self.logical_block_size_bytes.size_bytes() {
            return Err(Error::BlockSizeMismatch {
                table_logical_block_size_bytes: self.logical_block_size_bytes,
                block_length_bytes: BlockSize::new(backup_block.len()),
            });
        }
        let backup = Header::decode(backup_block)?;

        let mismatch = |m: BackupMismatchError| Err(Error::Backup(m));
        if backup.my_logical_block_address != self.header.alternate_logical_block_address {
            return mismatch(BackupMismatchError::MyLogicalBlockAddress);
        }
        if backup.alternate_logical_block_address != self.header.my_logical_block_address {
            return mismatch(BackupMismatchError::AlternateLogicalBlockAddress);
        }
        if backup.disk_guid != self.header.disk_guid {
            return mismatch(BackupMismatchError::DiskGuid);
        }
        if backup.first_usable_logical_block_address
            != self.header.first_usable_logical_block_address
        {
            return mismatch(BackupMismatchError::FirstUsableLogicalBlockAddress);
        }
        if backup.last_usable_logical_block_address != self.header.last_usable_logical_block_address
        {
            return mismatch(BackupMismatchError::LastUsableLogicalBlockAddress);
        }
        if backup.entry_count != self.header.entry_count {
            return mismatch(BackupMismatchError::EntryCount);
        }
        if backup.entry_size_bytes != self.header.entry_size_bytes {
            return mismatch(BackupMismatchError::EntrySize);
        }
        if backup.entry_array_crc != self.header.entry_array_crc {
            return mismatch(BackupMismatchError::EntryArrayCrc);
        }
        if backup.entry_array_logical_block_address
            != self.backup_entry_array_logical_block_address()
        {
            return mismatch(BackupMismatchError::EntryArrayLogicalBlockAddress);
        }

        // Validates the bytes the caller actually read, which is the point: the field comparison
        // above only proves the two headers agree, not that the backup array on the disk is intact.
        check_entry_array(&backup, backup_entries)?;
        Ok(())
    }

    /// Check the device is the size the header says it is.
    ///
    /// `device_blocks` is the device's own block count. Equality is required: a table cloned onto
    /// a smaller or larger disk, or a disk grown under its table, is a resize for a tool to
    /// perform, and not a table to accept. [`PartitionTable::parse`] cannot
    /// make this check because it never sees the device.
    ///
    /// # Errors
    ///
    /// [`DiskSizeError`] when `device_blocks` is not the header's block count.
    ///
    /// # Examples
    ///
    /// ```
    /// # use globally_unique_id_partition_table::PartitionTable;
    /// # let disk = globally_unique_id_partition_table::testing::sample_disk();
    /// let table = PartitionTable::parse(&disk[512..1024], &disk[1024..1024 + 16384])?;
    /// table.check_disk_size(131_072)?;
    /// # Ok::<(), Box<dyn core::error::Error>>(())
    /// ```
    ///
    /// Name: ratified 2026-11-20.
    pub fn check_disk_size(&self, device_blocks: u64) -> Result<(), DiskSizeError> {
        if self.block_count() == device_blocks {
            Ok(())
        } else {
            Err(DiskSizeError {
                header_blocks: self.block_count(),
                device_blocks,
            })
        }
    }

    /// The decoded primary header.
    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The GUID naming this disk.
    pub fn disk_guid(&self) -> Uuid {
        self.header.disk_guid
    }

    /// The logical block size, taken from the length of the header block.
    ///
    /// Name: ratified 2026-12-27.
    pub fn logical_block_size_bytes(&self) -> BlockSize {
        self.logical_block_size_bytes
    }

    /// How many blocks the disk has, according to the header (`alternate_logical_block_address + 1`).
    pub fn block_count(&self) -> u64 {
        self.header
            .alternate_logical_block_address
            .logical_block_address()
            + 1
    }

    /// First block a partition may occupy.
    ///
    /// Name: ratified 2026-11-20.
    pub fn first_usable_logical_block_address(&self) -> LogicalBlockAddress {
        self.header.first_usable_logical_block_address
    }

    /// Last block a partition may occupy, inclusive.
    ///
    /// Name: ratified 2026-11-20.
    pub fn last_usable_logical_block_address(&self) -> LogicalBlockAddress {
        self.header.last_usable_logical_block_address
    }

    /// Where the backup header goes: the last block of the disk.
    ///
    /// Name: ratified 2026-11-20.
    pub fn backup_header_logical_block_address(&self) -> LogicalBlockAddress {
        self.header.alternate_logical_block_address
    }

    /// Where the primary entry array goes.
    ///
    /// Name: ratified 2026-11-20.
    pub fn primary_entry_array_logical_block_address(&self) -> LogicalBlockAddress {
        self.header.entry_array_logical_block_address
    }

    /// Where the backup entry array goes: immediately below the backup header.
    ///
    /// Name: ratified 2026-11-20.
    pub fn backup_entry_array_logical_block_address(&self) -> LogicalBlockAddress {
        LogicalBlockAddress::new(
            self.header
                .alternate_logical_block_address
                .logical_block_address()
                - self.entry_array_blocks(),
        )
    }

    /// How many blocks the entry array occupies. 32 for the usual 16 KiB array on a 512-byte disk,
    /// 4 on a 4K-native one.
    pub fn entry_array_blocks(&self) -> u64 {
        (self.entries.len() as u64).div_ceil(self.logical_block_size_bytes.size_bytes() as u64)
    }

    /// How many entries the array holds, used or not.
    pub fn entry_count(&self) -> u32 {
        self.header.entry_count
    }

    /// The entry array bytes, exactly `entry_count * entry_size_bytes` of them: what to write at
    /// [`PartitionTable::primary_entry_array_logical_block_address`] and again at
    /// [`PartitionTable::backup_entry_array_logical_block_address`]. Both copies are the same
    /// bytes, which is why there is one accessor.
    pub fn entry_array(&self) -> &'a [u8] {
        self.entries
    }

    /// Entry `index`, used or not. `None` past the end of the array.
    ///
    /// Name: ratified 2026-11-20. `get` is the standard library's word for a checked lookup
    /// by index.
    pub fn get(&self, index: usize) -> Option<Entry> {
        let start = index.checked_mul(self.header.entry_size_bytes as usize)?;
        let end = start.checked_add(entry::ENTRY_BYTES)?;
        let bytes: &[u8; entry::ENTRY_BYTES] = self.entries.get(start..end)?.try_into().ok()?;
        Some(Entry::decode(bytes))
    }

    /// The used partitions, with their zero-based index in the array.
    ///
    /// The index matters and is not just a counter: it is what `sgdisk` and `parted` print as the
    /// partition *number* (plus one), and what Linux turns into `/dev/sda1`. A table may have a
    /// hole, an unused entry 1 between used entries 0 and 2, and the numbering survives it.
    pub fn partitions(&self) -> impl Iterator<Item = (usize, Entry)> + '_ {
        (0..self.header.entry_count as usize)
            .filter_map(|i| self.get(i).map(|e| (i, e)))
            .filter(|(_, e)| e.is_used())
    }

    /// Check the block read from LBA 0 is a protective MBR for this disk.
    ///
    /// Separate from [`PartitionTable::parse`] for the same reason
    /// [`PartitionTable::check_backup`] is: it is a different block, and a
    /// caller that has only read LBA 1 and the array should not be forced to read another. See
    /// [`crate::master_boot_record`] for what "protective" means and why a hybrid MBR is refused.
    ///
    /// # Errors
    ///
    /// [`Error::BlockSizeMismatch`] when `block` is not the table's logical block size, and
    /// [`Error::MasterBootRecord`] with the first problem the record has.
    ///
    /// # Examples
    ///
    /// ```
    /// # use globally_unique_id_partition_table::PartitionTable;
    /// # let disk = globally_unique_id_partition_table::testing::sample_disk();
    /// let table = PartitionTable::parse(&disk[512..1024], &disk[1024..1024 + 16384])?;
    /// table.check_protective_master_boot_record(&disk[..512])?;
    /// # Ok::<(), globally_unique_id_partition_table::Error>(())
    /// ```
    ///
    /// Name: ratified 2026-11-20.
    #[doc(alias = "MBR")]
    pub fn check_protective_master_boot_record(&self, block: &[u8]) -> Result<(), Error> {
        if block.len() != self.logical_block_size_bytes.size_bytes() {
            return Err(Error::BlockSizeMismatch {
                table_logical_block_size_bytes: self.logical_block_size_bytes,
                block_length_bytes: BlockSize::new(block.len()),
            });
        }
        master_boot_record::validate(block, self.block_count())
    }

    /// Write the protective MBR for this disk into `block` (destined for LBA 0).
    ///
    /// # Errors
    ///
    /// [`Error::BlockSizeMismatch`] when `block` is not the table's logical block size.
    ///
    /// # Examples
    ///
    /// ```
    /// # use globally_unique_id_partition_table::PartitionTable;
    /// # let disk = globally_unique_id_partition_table::testing::sample_disk();
    /// let table = PartitionTable::parse(&disk[512..1024], &disk[1024..1024 + 16384])?;
    /// let mut block = [0u8; 512];
    /// table.write_protective_master_boot_record(&mut block)?;
    /// # Ok::<(), globally_unique_id_partition_table::Error>(())
    /// ```
    ///
    /// Name: ratified 2026-11-20.
    #[doc(alias = "MBR")]
    pub fn write_protective_master_boot_record(&self, block: &mut [u8]) -> Result<(), Error> {
        if block.len() != self.logical_block_size_bytes.size_bytes() {
            return Err(Error::BlockSizeMismatch {
                table_logical_block_size_bytes: self.logical_block_size_bytes,
                block_length_bytes: BlockSize::new(block.len()),
            });
        }
        master_boot_record::write(block, self.block_count())
    }

    /// Write the primary header into `block` (destined for LBA 1).
    ///
    /// # Errors
    ///
    /// [`Error::BlockSizeMismatch`] when `block` is not the table's logical block size.
    ///
    /// # Examples
    ///
    /// ```
    /// # use globally_unique_id_partition_table::PartitionTable;
    /// # let disk = globally_unique_id_partition_table::testing::sample_disk();
    /// let table = PartitionTable::parse(&disk[512..1024], &disk[1024..1024 + 16384])?;
    /// let mut block = [0u8; 512];
    /// table.write_primary_header(&mut block)?;
    /// # Ok::<(), globally_unique_id_partition_table::Error>(())
    /// ```
    pub fn write_primary_header(&self, block: &mut [u8]) -> Result<(), Error> {
        if block.len() != self.logical_block_size_bytes.size_bytes() {
            return Err(Error::BlockSizeMismatch {
                table_logical_block_size_bytes: self.logical_block_size_bytes,
                block_length_bytes: BlockSize::new(block.len()),
            });
        }
        self.header.encode_into(block)
    }

    /// Write the backup header into `block` (destined for
    /// [`PartitionTable::backup_header_logical_block_address`]).
    ///
    /// The same header with the two LBA fields swapped and the array pointer moved. Everything else
    /// is identical, which is what [`PartitionTable::check_backup`] relies
    /// on.
    ///
    /// # Errors
    ///
    /// [`Error::BlockSizeMismatch`] when `block` is not the table's logical block size.
    ///
    /// # Examples
    ///
    /// ```
    /// # use globally_unique_id_partition_table::PartitionTable;
    /// # let disk = globally_unique_id_partition_table::testing::sample_disk();
    /// let table = PartitionTable::parse(&disk[512..1024], &disk[1024..1024 + 16384])?;
    /// let mut block = [0u8; 512];
    /// table.write_backup_header(&mut block)?;
    /// # Ok::<(), globally_unique_id_partition_table::Error>(())
    /// ```
    pub fn write_backup_header(&self, block: &mut [u8]) -> Result<(), Error> {
        if block.len() != self.logical_block_size_bytes.size_bytes() {
            return Err(Error::BlockSizeMismatch {
                table_logical_block_size_bytes: self.logical_block_size_bytes,
                block_length_bytes: BlockSize::new(block.len()),
            });
        }
        self.backup_header().encode_into(block)
    }

    /// The header [`PartitionTable::write_backup_header`] encodes. Split out so that
    /// `verification::a_backup_header_restores_the_table_it_was_written_from` proves the field
    /// mapping on symbolic disk sizes without a CRC, which `encode_into` adds and the header round
    /// trip proves separately.
    pub(crate) fn backup_header(&self) -> Header {
        Header {
            my_logical_block_address: self.header.alternate_logical_block_address,
            alternate_logical_block_address: self.header.my_logical_block_address,
            entry_array_logical_block_address: self.backup_entry_array_logical_block_address(),
            ..self.header
        }
    }
}

/// The primary header a backup header at `last` describes, in the orientation
/// [`PartitionTable::parse_backup`] documents: `MyLBA` 1, `AlternateLBA` the last block, the array at
/// block 2.
pub(crate) fn primary_from_backup(backup: Header, last: u64) -> Header {
    Header {
        my_logical_block_address: PRIMARY_HEADER_LOGICAL_BLOCK_ADDRESS,
        alternate_logical_block_address: LogicalBlockAddress::new(last),
        entry_array_logical_block_address: LogicalBlockAddress::new(
            PRIMARY_HEADER_LOGICAL_BLOCK_ADDRESS.logical_block_address() + 1,
        ),
        ..backup
    }
}

/// Trim the caller's buffer to the array the header describes, and check its CRC.
///
/// Shared by [`PartitionTable::parse`] and
/// [`PartitionTable::check_backup`] so that the backup's array is held to
/// the same standard as the primary's, which is the whole point of having a backup.
pub(crate) fn check_entry_array<'a>(
    header: &Header,
    supplied: &'a [u8],
) -> Result<&'a [u8], Error> {
    if header.entry_size_bytes < entry::ENTRY_BYTES_U32 {
        return Err(Error::EntrySizeTooSmall {
            size_bytes: header.entry_size_bytes,
        });
    }
    if !header.entry_size_bytes.is_multiple_of(8) {
        return Err(Error::EntrySizeNotMultipleOfEight {
            size_bytes: header.entry_size_bytes,
        });
    }
    if header.entry_count == 0 {
        return Err(Error::ZeroEntryCount);
    }
    let need = header
        .entry_array_size_bytes()
        .ok_or(Error::EntryCountOverflow {
            entry_count: header.entry_count,
        })?;
    let entries = supplied.get(..need).ok_or(Error::EntryArrayTruncated {
        needed_bytes: need,
        supplied_length_bytes: supplied.len(),
    })?;

    let computed = crc32(entries);
    if computed != header.entry_array_crc {
        return Err(Error::EntryArrayCrc {
            stored: header.entry_array_crc,
            computed,
        });
    }
    Ok(entries)
}

/// How many blocks the entry array occupies, from a header and a block size.
pub(crate) fn array_blocks(
    header: &Header,
    logical_block_size_bytes: BlockSize,
) -> Result<u64, Error> {
    let bytes = header
        .entry_array_size_bytes()
        .ok_or(Error::EntryCountOverflow {
            entry_count: header.entry_count,
        })? as u64;
    Ok(bytes.div_ceil(logical_block_size_bytes.size_bytes() as u64))
}

/// Every rule about where partitions may sit, applied to an entry array.
///
/// The overlap check is the quadratic one and it is deliberately not clever: 128 entries is 8,128
/// comparisons, which is nothing, and a sort would need a scratch buffer this crate does not have.
pub(crate) fn check_partitions(
    entries: &[u8],
    entry_size_bytes: usize,
    header: &Header,
) -> Result<(), Error> {
    let count = entries.len() / entry_size_bytes;
    let at = |i: usize| -> Entry {
        let start = i * entry_size_bytes;
        Entry::decode(
            entries[start..start + entry::ENTRY_BYTES]
                .try_into()
                .unwrap(),
        )
    };

    for i in 0..count {
        let e = at(i);
        if !e.is_used() {
            continue;
        }
        let offset = ByteOffset::new((i * entry_size_bytes) as u64);
        if e.last_logical_block_address < e.first_logical_block_address {
            return Err(Error::PartitionRange { index: i, offset });
        }
        if e.first_logical_block_address < header.first_usable_logical_block_address
            || e.last_logical_block_address > header.last_usable_logical_block_address
        {
            return Err(Error::PartitionOutsideUsable { index: i, offset });
        }
        for j in (i + 1)..count {
            if e.overlaps(&at(j)) {
                return Err(Error::PartitionsOverlap {
                    first: i,
                    second: j,
                    offset: ByteOffset::new((j * entry_size_bytes) as u64),
                });
            }
        }
    }
    Ok(())
}
