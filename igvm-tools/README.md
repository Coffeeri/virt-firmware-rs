
## igvm related linux applications.

### igvm-inspect

Inspect igvm files, print informations to the console.

### igvm-wrap

Wrap traditional firmware images (flash/rom) into an igvm.

#### Intel TDX

Use the complete TDVF image, including its configuration firmware volume when
present. EDK II OVMF and Project Oak stage0 TDX both describe their launch
layout in the firmware. The wrapper reads BFV, CFV, TD_HOB and TempMem
sections in descriptor order. It emits a TDX-only IGVM v1 image with private
4 KiB pages. BFV contents are extended into MRTD. CFV, TempMem and TD HOB
pages are added without extending their contents. The page additions still
contribute to MRTD. The guest policy requests SEPT_VE_DISABLE and disallows
debug and migration. A KVM loader translates these IGVM policy fields into
TD attributes. TD-Shim layouts using PermMem or separate payload
sections are outside this mode.

Wrap the firmware once. The same image can be used with different VM memory maps.

```sh
igvm-wrap --tdx -i OVMF.inteltdx.fd -o ovmf.igvm
igvm-wrap --tdx -i stage0_bin_tdx -o oak.igvm
```

At launch a TDVF-aware VMM reads the firmware bytes from the IGVM page data.
For OVMF and Oak, follow the TDX metadata offset in the GUID table below
4 GiB to the TDVF descriptor. The section of type 2 (TD_HOB) gives the
GPA and capacity. IGVM itself has no TD-HOB marker. Both the HOB and
temporary RAM appear as normal private, unmeasured, zero-filled pages.

Parse the descriptor before importing the first private page. Oak can list
the HOB before the boot firmware. Check that the HOB range is backed by the
expected IGVM pages. Build the PI HOB list for the actual VM in a zeroed
staging buffer of that size, checking that the PHIT, resource descriptors
and end marker fit. Pass its guest address in `KVM_TDX_INIT_VCPU.data`.
Replay the IGVM pages in order, using the prepared bytes when importing
the HOB range. Finalize the TD and start its vCPUs. A loader that only
replays the IGVM directives will deliver an empty HOB.

See the [IGVM page data definition](https://docs.rs/igvm_defs/0.5.0/igvm_defs/struct.IGVM_VHS_PAGE_DATA.html),
[Intel TDVF Design Guide §§4.1–4.2 and 11](https://cdrdv2-public.intel.com/733585/tdx-virtual-firmware-design-guide-rev-004-20231206.pdf)
and [Linux KVM TDX API](https://docs.kernel.org/virt/kvm/x86/intel-tdx.html).

### igvm-update

Update OVMF igvm images (created by igvm-wrap), add efi binary
(typically an UKI) and optionally a shim binary for direct kernel
boot.  Requires edk2-stable202511 or newer.

### igvm-elfis

Convert elf binaries (as created by mefisto crate) into igvm files.
