use log::debug;
use uefi::proto::unsafe_protocol;
use uefi::{Result, Status};

use crate::raw::vmlaunchupdate::{
    VMLaunchUpdateCapabilities, VMLaunchUpdateControl, VMLaunchUpdateProtocol,
};

#[derive(Debug)]
#[unsafe_protocol(VMLaunchUpdateProtocol::GUID)]
pub struct VMLaunchUpdate(VMLaunchUpdateProtocol);

impl VMLaunchUpdate {
    pub fn get_capabilities(&self) -> Result<VMLaunchUpdateCapabilities> {
        let caps = unsafe { (self.0.get_capabilities)(&self.0) };
        Ok(caps.into())
    }

    fn set_control(&self, ctrl: VMLaunchUpdateControl) -> Result<()> {
        let status = unsafe { (self.0.set_control)(&self.0, ctrl.into()) };
        debug!("set-control: {status}");
        match status {
            Status::SUCCESS => Ok(()),
            _ => Err(status.into()),
        }
    }

    fn set_image(&self, image: &[u8]) -> Result<()> {
        let base = image.as_ptr().cast();
        let size = image.len() as u64;
        let status = unsafe { (self.0.set_image)(&self.0, base, size) };
        debug!("set-image: {status}");
        match status {
            Status::SUCCESS => Ok(()),
            _ => Err(status.into()),
        }
    }

    fn load(&self) -> Result<()> {
        let status = unsafe { (self.0.load)(&self.0) };
        debug!("load: {status}");
        match status {
            Status::SUCCESS => Ok(()),
            _ => Err(status.into()),
        }
    }

    pub fn load_igvm(&self, image: &[u8], once: bool) -> Result<()> {
        let ctrl = VMLaunchUpdateControl::new()
            .with_format_igvm(true)
            .with_ctrl_once(once);
        self.set_control(ctrl)?;
        self.set_image(image)?;
        self.load()?;
        Ok(())
    }

    pub fn launch(&self) {
        let status = unsafe { (self.0.launch)(&self.0) };
        // should not happen
        debug!("launch: {status} (Oops?)");
    }
}
