use igvm::{IgvmDirectiveHeader as Directive, IgvmFile, IsolationType};
use virtfw_igvm_tools::ovmfmeta::{OVMF_META_LIST, OVMF_META_TDX_LIST};
use virtfw_igvm_tools::tdx::wrap_tdx;

const HOB: u64 = 0x10_0000;
const ROM: u64 = 0xffff_f000;

// A legacy offset footer or an EDK II GUID table pointing at the same descriptor.
fn firmware(guid_table: bool) -> Vec<u8> {
    let mut image = vec![0xa5; 4096];
    let mut descriptor = Vec::from(*b"TDVF");
    descriptor.extend(112u32.to_le_bytes());
    descriptor.extend(1u32.to_le_bytes());
    descriptor.extend(3u32.to_le_bytes());
    for (gpa, size, raw, kind, attrs) in [
        (HOB, 8192u64, 0u32, 2u32, 0u32),
        (ROM, 4096, 4096, 0, 1),
        (0, 4096, 0, 3, 0),
    ] {
        descriptor.extend(0u32.to_le_bytes());
        descriptor.extend(raw.to_le_bytes());
        descriptor.extend(gpa.to_le_bytes());
        descriptor.extend(size.to_le_bytes());
        descriptor.extend(kind.to_le_bytes());
        descriptor.extend(attrs.to_le_bytes());
    }
    image[256..256 + descriptor.len()].copy_from_slice(&descriptor);
    if guid_table {
        let mut footer = Vec::from((4096u32 - 256).to_le_bytes());
        footer.extend(22u16.to_le_bytes());
        footer.extend(OVMF_META_TDX_LIST.to_bytes());
        footer.extend(40u16.to_le_bytes());
        footer.extend(OVMF_META_LIST.to_bytes());
        image[4096 - 32 - 40..4096 - 32].copy_from_slice(&footer);
    } else {
        image[4096 - 32..4096 - 28].copy_from_slice(&256u32.to_le_bytes());
    }
    image
}

#[test]
fn preserves_launch_order_contents_and_measurement_flags() {
    for guid_table in [false, true] {
        let fw = firmware(guid_table);
        let mut blob = Vec::new();
        wrap_tdx(&fw).unwrap().serialize(&mut blob).unwrap();
        let image = IgvmFile::new_from_binary(&blob, Some(IsolationType::Tdx)).unwrap();
        assert_eq!(image.directives().len(), 4);
        for (d, expected) in image.directives().iter().zip([HOB, HOB + 4096, ROM, 0]) {
            let Directive::PageData {
                gpa,
                flags,
                data_type,
                data,
                ..
            } = d
            else {
                panic!("expected only firmware pages");
            };
            assert_eq!(*gpa, expected);
            assert_eq!(*data_type, igvm_defs::IgvmPageDataType::NORMAL);
            assert!(!flags.shared() && !flags.is_2mb_page());
            assert_eq!(flags.unmeasured(), *gpa != ROM);
            if *gpa == ROM {
                assert_eq!(data, &fw);
            } else {
                assert!(data.is_empty());
            }
        }
    }
}

#[test]
fn zero_pads_file_sections_to_the_declared_memory_size() {
    let mut fw = firmware(false);
    // Replace the final TempMem entry with a short CFV and a second empty page.
    fw[336..340].copy_from_slice(&15u32.to_le_bytes());
    fw[340..344].copy_from_slice(&5u32.to_le_bytes());
    fw[352..360].copy_from_slice(&8192u64.to_le_bytes());
    fw[360..364].copy_from_slice(&1u32.to_le_bytes());
    let mut bytes = Vec::new();
    wrap_tdx(&fw).unwrap().serialize(&mut bytes).unwrap();
    let image = IgvmFile::new_from_binary(&bytes, Some(IsolationType::Tdx)).unwrap();
    let [Directive::PageData {
        gpa: 0,
        flags,
        data,
        ..
    }, Directive::PageData {
        gpa: 4096,
        data: zeros,
        ..
    }] = &image.directives()[3..]
    else {
        panic!("missing CFV pages");
    };
    assert!(flags.unmeasured());
    assert_eq!(&data[..5], &fw[15..20]);
    assert!(data[5..].iter().all(|b| *b == 0) && zeros.is_empty());
}

#[test]
fn requires_the_descriptor_to_survive_wrapping() {
    // The ROM and GUID footer are mapped. The footer points to a valid TDVF
    // descriptor in a separate file page that no section will load.
    let rom = firmware(true);
    let mut fw = vec![0; 4096];
    fw[256..368].copy_from_slice(&rom[256..368]);
    fw[304..308].copy_from_slice(&4096u32.to_le_bytes());
    fw.extend(rom);
    let footer = fw.len() - 32 - 40;
    fw[footer..footer + 4].copy_from_slice(&(8192u32 - 256).to_le_bytes());
    let error = wrap_tdx(&fw).expect_err("descriptor omitted from IGVM");
    assert!(error.to_string().contains("preserve the firmware metadata"));
}

#[test]
fn rejects_incomplete_or_ambiguous_metadata() {
    let fw = firmware(true);
    // Each mutation on its own must fail, including overlap with HOB page two.
    for (field, bytes) in [
        (256, &b"BAD!"[..]),
        (260, &16u32.to_le_bytes()),
        (264, &2u32.to_le_bytes()),
        (268, &4u32.to_le_bytes()),
        (276, &1u32.to_le_bytes()),      // unexpected HOB file data
        (304, &4096u32.to_le_bytes()),   // BFV outside firmware
        (312, &0xf000u64.to_le_bytes()), // no BFV at reset
        (308, &4081u32.to_le_bytes()),   // reset vector present, last ROM bytes missing
        (332, &0u32.to_le_bytes()),      // unmeasured BFV
        (344, &(HOB + 4096).to_le_bytes()),
        (344, &1u64.to_le_bytes()),              // unaligned TempMem
        (344, &(u64::MAX - 4095).to_le_bytes()), // wraps
        (360, &2u32.to_le_bytes()),              // second HOB
        (360, &4u32.to_le_bytes()),              // unsupported PermMem
        (364, &2u32.to_le_bytes()),              // PAGE.AUG
    ] {
        let mut invalid = fw.clone();
        invalid[field..field + bytes.len()].copy_from_slice(bytes);
        assert!(wrap_tdx(&invalid).is_err(), "accepted mutation at {field}");
    }
}
