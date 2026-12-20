//! The few declarations of Linux's `<linux/perf_event.h>` the crate
//! uses. `libc` has the system call but not these. A wrong offset or bit
//! would count something else without a sign, so the module compares
//! them with the kernel's header when it loads (`test/abi.c`).

/// `struct perf_event_attr` as of `PERF_ATTR_SIZE_VER0`, the first 64
/// bytes, which every kernel takes; later fields stay zero.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PerfEventAttr {
    pub type_: u32,
    pub size: u32,
    pub config: u64,
    pub sample_period: u64,
    pub sample_type: u64,
    pub read_format: u64,
    /// The bit fields of the C structure, from `disabled` at bit 0.
    pub flags: u64,
    pub wakeup_events: u32,
    pub bp_type: u32,
    pub config1: u64,
}

pub const PERF_ATTR_SIZE_VER0: u32 = 64;

pub const PERF_TYPE_HARDWARE: u32 = 0;
pub const PERF_COUNT_HW_CPU_CYCLES: u64 = 0;
pub const PERF_COUNT_HW_INSTRUCTIONS: u64 = 1;
pub const PERF_COUNT_HW_CACHE_REFERENCES: u64 = 2;
pub const PERF_COUNT_HW_CACHE_MISSES: u64 = 3;
pub const PERF_COUNT_HW_BRANCH_INSTRUCTIONS: u64 = 4;
pub const PERF_COUNT_HW_BRANCH_MISSES: u64 = 5;
/// The type of the unit of a kind of cores goes in the high half of
/// `config` of a hardware event, since Linux 5.13 on Intel.
pub const PERF_PMU_TYPE_SHIFT: u32 = 32;

/// The common events of the PMU of the Arm architecture (PMUv3) for the
/// branches: branches architecturally executed, taken or not, and of
/// those the ones mispredicted. Raw codes, in `config` of an event whose
/// type is that of the unit.
pub const ARM_BR_RETIRED: u64 = 0x21;
pub const ARM_BR_MIS_PRED_RETIRED: u64 = 0x22;

pub const PERF_FORMAT_GROUP: u64 = 1 << 3;

pub const FLAG_DISABLED: u64 = 1 << 0;
pub const FLAG_INHERIT: u64 = 1 << 1;
pub const FLAG_PINNED: u64 = 1 << 2;
pub const FLAG_EXCLUDE_KERNEL: u64 = 1 << 5;
pub const FLAG_EXCLUDE_HV: u64 = 1 << 6;

pub const PERF_FLAG_FD_CLOEXEC: u64 = 1 << 3;

/// `_IO('$', 0)` and `_IO('$', 1)`, the same on x86-64 and AArch64.
pub const PERF_EVENT_IOC_ENABLE: u64 = 0x2400;
pub const PERF_EVENT_IOC_DISABLE: u64 = 0x2401;
/// Apply an `ioctl` to the whole group of a leader.
pub const PERF_IOC_FLAG_GROUP: u64 = 1;

/// The flags of the leader of a group: opened disabled, kept on the
/// hardware all the time or put into an error state, user space only,
/// and copied into every thread and process its thread starts later.
pub const LEADER_FLAGS: u64 =
    FLAG_DISABLED | FLAG_INHERIT | FLAG_PINNED | FLAG_EXCLUDE_KERNEL | FLAG_EXCLUDE_HV;
/// The flags of a member: it follows its leader, which only a leader
/// may be pinned. The kernel refuses a member whose inheritance is not
/// that of its leader.
pub const MEMBER_FLAGS: u64 = FLAG_INHERIT | FLAG_EXCLUDE_KERNEL | FLAG_EXCLUDE_HV;

/// An event of a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// One of the kernel's generic hardware events, `PERF_COUNT_HW_*`,
    /// on the unit of a kind of cores, by its type, or on any with
    /// `None`.
    Hardware { id: u64, unit: Option<u32> },
    /// An event in the codes of a unit, which the type names.
    Raw { code: u64, unit: u32 },
}

impl Event {
    /// Whether the event names a unit, which makes an error of its
    /// opening one of that kind of cores.
    pub const fn names_unit(self) -> bool {
        matches!(
            self,
            Event::Hardware { unit: Some(_), .. } | Event::Raw { .. }
        )
    }
}

/// The attributes of an event of a group.
pub const fn attr(event: Event, leader: bool) -> PerfEventAttr {
    let (type_, config) = match event {
        Event::Hardware { id, unit: Some(t) } => {
            (PERF_TYPE_HARDWARE, id | ((t as u64) << PERF_PMU_TYPE_SHIFT))
        }
        Event::Hardware { id, unit: None } => (PERF_TYPE_HARDWARE, id),
        Event::Raw { code, unit } => (unit, code),
    };
    PerfEventAttr {
        type_,
        size: PERF_ATTR_SIZE_VER0,
        config,
        sample_period: 0,
        sample_type: 0,
        read_format: PERF_FORMAT_GROUP,
        flags: if leader { LEADER_FLAGS } else { MEMBER_FLAGS },
        wakeup_events: 0,
        bp_type: 0,
        config1: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{offset_of, size_of};

    #[test]
    fn layout_is_that_of_version_0() {
        assert_eq!(size_of::<PerfEventAttr>(), PERF_ATTR_SIZE_VER0 as usize);
        assert_eq!(offset_of!(PerfEventAttr, config), 8);
        assert_eq!(offset_of!(PerfEventAttr, read_format), 32);
        assert_eq!(offset_of!(PerfEventAttr, flags), 40);
        assert_eq!(offset_of!(PerfEventAttr, config1), 56);
    }

    #[test]
    fn every_event_is_inherited() {
        assert_ne!(LEADER_FLAGS & FLAG_INHERIT, 0);
        assert_ne!(MEMBER_FLAGS & FLAG_INHERIT, 0);
    }

    #[test]
    fn unit_goes_in_the_high_half() {
        let hw = |id, unit| Event::Hardware { id, unit };
        let a = attr(hw(PERF_COUNT_HW_INSTRUCTIONS, Some(8)), true);
        assert_eq!((a.type_, a.config), (PERF_TYPE_HARDWARE, (8u64 << 32) | 1));
        assert_eq!(attr(hw(PERF_COUNT_HW_CPU_CYCLES, None), false).config, 0);
    }

    #[test]
    fn a_raw_event_takes_the_type_of_its_unit() {
        let a = attr(
            Event::Raw {
                code: ARM_BR_RETIRED,
                unit: 10,
            },
            true,
        );
        assert_eq!((a.type_, a.config), (10, 0x21));
        assert_eq!(a.flags, LEADER_FLAGS);
        assert!(Event::Raw { code: 0, unit: 10 }.names_unit());
        assert!(!Event::Hardware { id: 0, unit: None }.names_unit());
    }
}
