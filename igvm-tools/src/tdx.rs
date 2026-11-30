//! Wrap the TDVF launch layout used by OVMF and Oak stage0.
use std::error::Error;
use std::ops::Range;

use crate::ovmfmeta::{OvmfMeta, OvmfRegionType};
use igvm::{
    IgvmDirectiveHeader, IgvmFile, IgvmInitializationHeader, IgvmPlatformHeader, IgvmRevision,
};
use igvm_defs::{
    IgvmPageDataFlags, IgvmPageDataType, IgvmPlatformType, TdxPolicy, IGVM_TDX_PLATFORM_VERSION,
    IGVM_VHS_SUPPORTED_PLATFORM, PAGE_SIZE_4K,
};

/// Build a TDX-only image in firmware descriptor order.
pub fn wrap_tdx(firmware: &[u8]) -> Result<IgvmFile, Box<dyn Error>> {
    const COMPAT: u32 = 1;
    const RESET_VECTOR: u64 = 0xffff_fff0;
    let mut directives = Vec::new();
    let mut ranges: Vec<Range<u64>> = Vec::new();
    let mut has_reset = false;
    let mut has_hob = false;
    let (sections, required_start) = OvmfMeta::tdx_sections(firmware)?;
    let rom_base = (1u64 << 32)
        .checked_sub(firmware.len() as u64)
        .ok_or("TDVF exceeds 4 GiB")?;
    let mut mapped_bytes = 0;
    for entry in sections {
        let gpa = entry.mem_base.get();
        let size = entry.mem_size.get();
        let end = gpa.checked_add(size).ok_or("TDVF GPA range overflows")?;
        let raw_size = entry.file_size.get();
        let start = entry.file_base.get() as usize;
        let file_end = start
            .checked_add(raw_size as usize)
            .ok_or("TDVF file range overflows")?;
        let data = firmware
            .get(start..file_end)
            .ok_or("TDVF section outside input file")?;
        if size == 0
            || !gpa.is_multiple_of(PAGE_SIZE_4K)
            || !size.is_multiple_of(PAGE_SIZE_4K)
            || u64::from(raw_size) > size
            || (raw_size == 0 && start != 0)
        {
            return Err(format!("invalid TDVF section range at {gpa:#x}").into());
        }
        if ranges.iter().any(|r| gpa < r.end && r.start < end) {
            return Err(format!("overlapping TDVF section at {gpa:#x}").into());
        }
        ranges.push(gpa..end);
        // Bytes that keep their file offset as address stay readable as a
        // firmware image, which is how a VMM finds the TDVF descriptor.
        if gpa == rom_base + start as u64 {
            mapped_bytes += file_end.saturating_sub(start.max(required_start));
        }

        let kind = OvmfRegionType::new_tdx(entry.kind.get());
        let measured = match kind {
            OvmfRegionType::TdxFvCode if !data.is_empty() => {
                has_reset |= (gpa..gpa + u64::from(raw_size)).contains(&RESET_VECTOR);
                true
            }
            OvmfRegionType::TdxFvVars if !data.is_empty() => false,
            OvmfRegionType::TdxTdHob if data.is_empty() => {
                if has_hob {
                    return Err("duplicate TD HOB region".into());
                }
                has_hob = true;
                false
            }
            OvmfRegionType::TdxMemory if data.is_empty() => false,
            _ => {
                return Err(format!(
                    "unsupported TDVF section type {} or contents at {gpa:#x}",
                    entry.kind.get()
                )
                .into())
            }
        };
        if entry.flags.get() != u32::from(measured) {
            return Err(format!("unsupported TDVF section attributes at {gpa:#x}").into());
        }
        // Even empty PAGE_DATA directives occupy a header in the 32-bit IGVM file size.
        let pages = size / PAGE_SIZE_4K;
        if pages + directives.len() as u64 > u64::from(u32::MAX) / 32 {
            return Err("TDVF section exceeds IGVM file size limit".into());
        }
        let mut chunks = data.chunks(PAGE_SIZE_4K as usize);
        for page in 0..pages {
            directives.push(IgvmDirectiveHeader::PageData {
                gpa: gpa + page * PAGE_SIZE_4K,
                compatibility_mask: COMPAT,
                flags: IgvmPageDataFlags::new().with_unmeasured(!measured),
                data_type: IgvmPageDataType::NORMAL,
                data: chunks.next().unwrap_or_default().to_vec(),
            });
        }
    }
    if !has_reset || !has_hob {
        return Err("TDVF requires a BFV covering the reset vector and a TD HOB section".into());
    }
    if mapped_bytes != firmware.len() - required_start {
        return Err("TDVF layout does not preserve the firmware metadata for the VMM".into());
    }
    let platform = IgvmPlatformHeader::SupportedPlatform(IGVM_VHS_SUPPORTED_PLATFORM {
        compatibility_mask: COMPAT,
        highest_vtl: 0,
        platform_type: IgvmPlatformType::TDX,
        platform_version: IGVM_TDX_PLATFORM_VERSION,
        shared_gpa_boundary: 0,
    });
    let policy = IgvmInitializationHeader::GuestPolicy {
        compatibility_mask: COMPAT,
        policy: TdxPolicy::new().with_sept_ve_disable(1).into(),
    };
    Ok(IgvmFile::new(
        IgvmRevision::V1,
        vec![platform],
        vec![policy],
        directives,
    )?)
}
