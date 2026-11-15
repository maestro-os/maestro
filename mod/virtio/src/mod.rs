/*
 * Copyright 2026 Luc Lenôtre
 *
 * This file is part of Maestro.
 *
 * Maestro is free software: you can redistribute it and/or modify it under the
 * terms of the GNU General Public License as published by the Free Software
 * Foundation, either version 3 of the License, or (at your option) any later
 * version.
 *
 * Maestro is distributed in the hope that it will be useful, but WITHOUT ANY
 * WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR
 * A PARTICULAR PURPOSE. See the GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License along with
 * Maestro. If not, see <https://www.gnu.org/licenses/>.
 */

//! virtio device drivers

#![cfg_attr(not(maestro_builtin), no_std)]
#![cfg_attr(not(maestro_builtin), no_main)]

#[cfg(not(maestro_builtin))]
#[no_link]
extern crate kernel;

mod blkdev;

use blkdev::VirtioBlkDevOps;
use core::{any::Any, hint, mem::offset_of, todo};
use kernel::{
	device,
	device::{
		bus::{pci, pci::PciDev},
		manager::{DeviceManager, PhysicalDevice},
	},
	println,
	utils::{
		boxed::Box,
		collections::vec::Vec,
		errno,
		errno::{AllocResult, EResult},
	},
};

kernel::module!([]);

const VIRTIO_VENDOR_ID: u16 = 0x1af4;
const VIRTIO_DEVICE_ID_START: u16 = 0x1000;
const VIRTIO_DEVICE_ID_END: u16 = 0x1080;

const NON_TRANSITIONAL_NET_DEV: u16 = 1;
const NON_TRANSITIONAL_BLK_DEV: u16 = 2;
const NON_TRANSITIONAL_CONSOLE: u16 = 3;
const NON_TRANSITIONAL_ENTROPY_SOURCE: u16 = 4;
const NON_TRANSITIONAL_TRAD_MEM_BALLOONING: u16 = 5;

const TRANSITIONAL_NET_DEV: u16 = 0x1000;
const TRANSITIONAL_BLK_DEV: u16 = 0x1001;
const TRANSITIONAL_MEM_BALLOONING: u16 = 0x1002;
const TRANSITIONAL_CONSOLE: u16 = 0x1003;
const TRANSITIONAL_SCSI_HOST: u16 = 0x1004;
const TRANSITIONAL_ENTROPY_SOURCE: u16 = 0x1005;
const TRANSITIONAL_9P_TRANSPORT: u16 = 0x1009;

const VIRTIO_PCI_CAP_COMMON_CFG: u8 = 1;
const VIRTIO_PCI_CAP_NOTIFY_CFG: u8 = 2;
const VIRTIO_PCI_CAP_ISR_CFG: u8 = 3;
const VIRTIO_PCI_CAP_DEVICE_CFG: u8 = 4;
const VIRTIO_PCI_CAP_PCI_CFG: u8 = 5;
const VIRTIO_PCI_CAP_SHARED_MEMORY_CFG: u8 = 8;

/// Little-endian unsigned 16 bits
#[allow(non_camel_case_types)]
pub type le16 = u16;
/// Little-endian unsigned 32 bits
#[allow(non_camel_case_types)]
pub type le32 = u32;
/// Little-endian unsigned 64 bits
#[allow(non_camel_case_types)]
pub type le64 = u64;

#[repr(C)]
struct VirtioPciCap {
	cap_vndr: u8,
	cap_next: u8,
	cap_len: u8,
	cfg_type: u8,
	bar: u8,
	id: u8,
	padding: [u8; 2],
	offset: le32,
	length: le32,
}

#[repr(C)]
struct VirtioPciNotifyCap {
	cap: VirtioPciCap,
	notify_off_multiplier: le32,
}

#[repr(C)]
struct VirtioPciCommonCfg {
	device_feature_select: le32,
	device_feature: le32,
	driver_feature_select: le32,
	driver_feature: le32,
	config_msix_vector: le16,
	num_queues: le16,
	device_status: u8,
	config_generation: u8,

	queue_select: le16,
	queue_size: le16,
	queue_msix_vector: le16,
	queue_enable: le16,
	queue_notify_off: le16,
	queue_desc: le64,
	queue_driver: le64,
	queue_device: le64,
	queue_notif_config_data: le16,
	queue_reset: le16,

	admin_queue_index: le16,
	admin_queue_num: le16,
}

fn is_virtio_dev(vendor_id: u16, device_id: u16) -> bool {
	if vendor_id != VIRTIO_VENDOR_ID {
		return false;
	}
	if !(VIRTIO_DEVICE_ID_START..VIRTIO_DEVICE_ID_END).contains(&device_id) {
		return false;
	}
	true
}

/// Finds virtio capability of type `t` (`VIRTIO_PCI_CAP_*`).
///
/// If found, the function returns the BAR, offset and length for the capability.
///
/// If not found, the function returns `None`.
fn find_virtio_cap(dev: &PciDev, t: u8) -> Option<(u8, u32, u32)> {
	let (bus, device, func) = (dev.get_bus(), dev.get_device(), dev.get_function());
	dev.capabilities()
		.filter(|cap| cap.id == pci::CAP_VNDR)
		.find_map(|cap| {
			let off = cap.reg_off * 4;
			let cap_type = pci::read_byte(
				bus,
				device,
				func,
				off + offset_of!(VirtioPciCap, cfg_type) as u8,
			);
			let bar = pci::read_byte(bus, device, func, off + offset_of!(VirtioPciCap, bar) as u8);
			// Reject non matching capability, or invalid BAR
			if cap_type != t || bar > 5 {
				return None;
			}
			const OFFSET_REG: u8 = (offset_of!(VirtioPciCap, offset) / 4) as u8;
			const LENGTH_REG: u8 = (offset_of!(VirtioPciCap, length) / 4) as u8;
			Some((
				bar,
				pci::read_long(bus, device, func, cap.reg_off + OFFSET_REG),
				pci::read_long(bus, device, func, cap.reg_off + LENGTH_REG),
			))
		})
}

/// Resets the device, waiting for it to complete.
fn reset_dev(dev: &PciDev) -> EResult<()> {
	const DEVICE_STATUS_OFF: usize = offset_of!(VirtioPciCommonCfg, device_status);
	let (bar, off, length) =
		find_virtio_cap(dev, VIRTIO_PCI_CAP_COMMON_CFG).ok_or_else(|| errno!(ENODEV))?;
	let Some(Some(bar)) = dev.get_bars().get(bar as usize) else {
		return Err(errno!(ENODEV));
	};
	// Bound check
	let off = off as usize;
	let end = off
		.checked_add(length as usize)
		.ok_or_else(|| errno!(EINVAL))?;
	if end > bar.get_size() || (length as usize) < DEVICE_STATUS_OFF + 1 {
		return Err(errno!(EINVAL));
	}
	// Zero status
	unsafe { bar.write::<u8>(off + DEVICE_STATUS_OFF, 0) };
	// Wait for the status to read as zero
	while unsafe { bar.read::<u8>(off + DEVICE_STATUS_OFF) } != 0 {
		hint::spin_loop();
	}
	Ok(())
}

trait VirtioDeviceOps {
	/// Device-specific setup
	fn setup(&self, dev: &dyn PhysicalDevice) -> EResult<()>;
}

struct VirtioDevice {
	ops: Box<dyn VirtioDeviceOps>,
}

impl VirtioDevice {
	fn new(dev: &dyn PhysicalDevice) -> EResult<Option<Self>> {
		let pci_device_id = dev.get_device_id();
		if !is_virtio_dev(dev.get_vendor_id(), pci_device_id) {
			return Ok(None);
		}
		let virtio_device_id = pci_device_id.checked_sub(0x1040);
		let ops = if let Some(virtio_device_id) = virtio_device_id {
			// Non-transitional device
			match virtio_device_id {
				NON_TRANSITIONAL_NET_DEV => todo!(), // TODO add support
				NON_TRANSITIONAL_BLK_DEV => Box::new(VirtioBlkDevOps)?,
				NON_TRANSITIONAL_CONSOLE => todo!(), // TODO add support
				NON_TRANSITIONAL_ENTROPY_SOURCE => todo!(), // TODO add support
				NON_TRANSITIONAL_TRAD_MEM_BALLOONING => todo!(), // TODO add support
				_ => return Ok(None),
			}
		} else {
			// Transitional device
			match pci_device_id {
				// TODO
				_ => return Ok(None),
			}
		};
		let Some(pci_dev) = (dev as &dyn Any).downcast_ref::<PciDev>() else {
			// TODO support MMIO
			return Ok(None);
		};
		reset_dev(pci_dev)?;
		// TODO:
		// - set the acknowledge status bit
		// - set the driver status bit
		// - read feature bits and write the supported subset back
		// - Set FEATURES_OK status bit
		// - Re-read device status to ensure FEATURES_OK is still set. If not, abort
		let res = ops.setup(dev);
		if let Err(e) = res {
			// TODO set FAILED status bit
			return Err(e);
		}
		// TODO: set DRIVER_OK
		Ok(Some(VirtioDevice {
			ops,
		}))
	}
}

struct VirtioDeviceManager {
	devices: Vec<VirtioDevice>,
}

impl DeviceManager for VirtioDeviceManager {
	fn on_plug(&mut self, dev: &dyn PhysicalDevice) -> EResult<()> {
		let dev = VirtioDevice::new(dev)?;
		if let Some(dev) = dev {
			self.devices.push(dev)?;
		}
		Ok(())
	}

	fn on_unplug(&mut self, dev: &dyn PhysicalDevice) -> EResult<()> {
		let pci_device_id = dev.get_device_id();
		if !is_virtio_dev(dev.get_vendor_id(), pci_device_id) {
			return Ok(());
		}
		todo!() // remove device
	}
}

fn init_impl() -> AllocResult<()> {
	println!("Initialize virtio driver");
	device::manager::register(VirtioDeviceManager {
		devices: Vec::new(),
	})?;
	// TODO rescan PCI
	Ok(())
}

/// Called on module load
#[cfg_attr(not(maestro_builtin), unsafe(no_mangle))]
pub extern "C" fn init() -> bool {
	let res = init_impl();
	if let Err(e) = res {
		println!("Could not initialize virtio driver: {e}");
	}
	res.is_ok()
}

/// Called on module unload
#[cfg_attr(not(maestro_builtin), unsafe(no_mangle))]
pub extern "C" fn fini() {
	println!("Unload virtio driver");
	// TODO unregister manager
}
