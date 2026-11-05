use core::ffi::c_void;
use uefi_raw::{guid, Guid, Status};

pub use virtfw_libhw::fwcfg::vmfwupdate::VmFwUpdateCaps as VMLaunchUpdateCapabilities;
pub use virtfw_libhw::fwcfg::vmfwupdate::VmFwUpdateCtrl as VMLaunchUpdateControl;

#[derive(Debug)]
#[repr(C)]
pub struct VMLaunchUpdateProtocol {
    pub version: u64,
    pub get_capabilities: unsafe extern "efiapi" fn(this: *const Self) -> u64,
    pub set_control: unsafe extern "efiapi" fn(this: *const Self, control: u64) -> Status,
    pub set_image:
        unsafe extern "efiapi" fn(this: *const Self, image: *const c_void, size: u64) -> Status,
    pub set_opaque:
        unsafe extern "efiapi" fn(this: *const Self, opaque: *const c_void, size: u64) -> Status,
    pub load: unsafe extern "efiapi" fn(this: *const Self) -> Status,
    pub launch: unsafe extern "efiapi" fn(this: *const Self) -> Status,
}

impl VMLaunchUpdateProtocol {
    pub const GUID: Guid = guid!("136d1973-2de0-4736-b008-d60294728933");
}
