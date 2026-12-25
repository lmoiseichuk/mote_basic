//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The BASIC programs, and which of them is next. They run in the flash where they lie.
//!
//! Without the module `files` there is one program, at the beginning of the flash behind the firmware. With it there are
//! boot, main and others.

use crate::flash::Area;
use mote_machine::program::Program;
use mote_modules::programs::Programs;

/// Who knows where the programs lie: the list of the files, or nobody, because there is only one.
#[cfg(feature = "files")]
type Store = mote_modules::files::Files<crate::modules::files::OwnFlash>;
#[cfg(not(feature = "files"))]
type Store = mote_modules::programs::OnlyMain;

#[cfg(feature = "files")]
pub fn all(area: Area) -> Programs<Store> {
    Programs::new(Store::new(crate::modules::files::OwnFlash::new(area), crate::NUMBERS))
}

#[cfg(not(feature = "files"))]
pub fn all(_: Area) -> Programs<Store> {
    Programs::new(mote_modules::programs::OnlyMain)
}

/// The program that begins here, if it is a good one.
pub fn at(area: Area, position: usize) -> Option<Program<'static>> {
    Program::open(area.bytes().get(position..)?).ok()
}
