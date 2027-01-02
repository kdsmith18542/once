//! The library that `once` links to every program. `build.rs` compiles it and puts it in the `once` command.
//!
//! It uses only the C library, so that linking a program needs nothing but the system's linker.
//! `once-codegen` declares the same functions; text is a pointer to UTF-8 that ends with a zero byte.

#![no_std]

use core::ffi::{c_char, c_void, CStr};
use core::fmt::{self, Write};

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn abort() -> !;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { abort() }
}

/// Some prebuilt `compiler_builtins` objects for AArch64 Linux keep a
/// personality reference even with `panic=abort`; satisfy the linker.
#[cfg(all(target_arch = "aarch64", target_os = "linux"))]
#[no_mangle]
pub extern "C" fn rust_eh_personality() {}

/// Write a line of text to standard output.
#[no_mangle]
pub unsafe extern "C" fn print(text: *const c_char) -> i64 {
    output::write_line(CStr::from_ptr(text));
    0
}

#[no_mangle]
pub extern "C" fn once_show_int(value: i64) -> *mut c_char {
    show(format_args!("{value}"))
}

/// The shortest text that reads back as the same number. A whole number keeps its `.0`.
#[no_mangle]
pub extern "C" fn once_show_float(value: f64) -> *mut c_char {
    show(format_args!("{value:?}"))
}

#[no_mangle]
pub extern "C" fn once_show_bool(value: i64) -> *mut c_char {
    show(format_args!("{}", value != 0))
}

/// The text of `first` followed by the text of `second`, in new memory.
#[no_mangle]
pub unsafe extern "C" fn once_join_text(first: *const c_char, second: *const c_char) -> *mut c_char {
    let first = CStr::from_ptr(first).to_bytes();
    // Takes the zero byte at the end too
    let second = CStr::from_ptr(second).to_bytes_with_nul();
    let Some(length) = first.len().checked_add(second.len()) else { abort() };
    let joined: *mut u8 = malloc(length).cast();
    if joined.is_null() {
        abort();
    }
    joined.copy_from_nonoverlapping(first.as_ptr(), first.len());
    joined.add(first.len()).copy_from_nonoverlapping(second.as_ptr(), second.len());
    joined.cast()
}

/// Whether two texts have the same characters: 1 or 0.
#[no_mangle]
pub unsafe extern "C" fn once_same_text(first: *const c_char, second: *const c_char) -> i64 {
    (CStr::from_ptr(first) == CStr::from_ptr(second)).into()
}

/// Compare two texts byte by byte: -1, 0 or 1.
#[no_mangle]
pub unsafe extern "C" fn once_compare_text(first: *const c_char, second: *const c_char) -> i64 {
    let first = CStr::from_ptr(first).to_bytes();
    let second = CStr::from_ptr(second).to_bytes();
    let common = first.len().min(second.len());
    let mut index = 0;
    while index < common {
        if first[index] != second[index] {
            return if first[index] < second[index] { -1 } else { 1 };
        }
        index += 1;
    }
    if first.len() < second.len() {
        -1
    } else if first.len() > second.len() {
        1
    } else {
        0
    }
}

/// An array starts with a header of two words, and the second is the length.
#[no_mangle]
pub unsafe extern "C" fn once_runtime_load_length(array: *const i64) -> i64 {
    *array.add(1)
}

unsafe fn same_array_length(first: *const i64, second: *const i64) -> Option<usize> {
    let length = *first.add(1);
    (length == *second.add(1)).then_some(length as usize)
}

/// Structural equality for arrays of integers, bools or pointers.
#[no_mangle]
pub unsafe extern "C" fn once_same_array_int(first: *const i64, second: *const i64) -> i64 {
    let Some(length) = same_array_length(first, second) else { return 0 };
    let mut index = 0;
    while index < length {
        if *first.add(2 + index) != *second.add(2 + index) {
            return 0;
        }
        index += 1;
    }
    1
}

/// Structural equality for arrays of floats.
#[no_mangle]
pub unsafe extern "C" fn once_same_array_float(first: *const i64, second: *const i64) -> i64 {
    let Some(length) = same_array_length(first, second) else { return 0 };
    let mut index = 0;
    while index < length {
        let left = *(first.add(2 + index).cast::<f64>());
        let right = *(second.add(2 + index).cast::<f64>());
        if left != right {
            return 0;
        }
        index += 1;
    }
    1
}

/// Structural equality for arrays of strings, comparing their characters.
#[no_mangle]
pub unsafe extern "C" fn once_same_array_text(first: *const i64, second: *const i64) -> i64 {
    let Some(length) = same_array_length(first, second) else { return 0 };
    let mut index = 0;
    while index < length {
        let left = CStr::from_ptr(*first.add(2 + index) as *const c_char);
        let right = CStr::from_ptr(*second.add(2 + index) as *const c_char);
        if left != right {
            return 0;
        }
        index += 1;
    }
    1
}

unsafe fn write_bytes(out: *mut u8, position: &mut usize, bytes: &[u8]) {
    let mut index = 0;
    while index < bytes.len() {
        *out.add(*position + index) = bytes[index];
        index += 1;
    }
    *position += bytes.len();
}

/// Render an array as `[a, b, c]`; kind 0=Int, 1=Float, 2=Bool, 3=Str.
unsafe fn show_array(array: *const i64, kind: u8) -> *mut c_char {
    let length = *array.add(1) as usize;
    let mut capacity = 4usize;
    if kind == 3 {
        let mut index = 0;
        while index < length {
            let pointer = *array.add(2 + index) as *const c_char;
            capacity += CStr::from_ptr(pointer).to_bytes().len() + 2;
            index += 1;
        }
    } else {
        capacity += length * 64;
    }
    let out: *mut u8 = malloc(capacity).cast();
    if out.is_null() {
        abort();
    }
    let mut position = 0usize;
    write_bytes(out, &mut position, b"[");
    let mut index = 0;
    while index < length {
        if index > 0 {
            write_bytes(out, &mut position, b", ");
        }
        let element = *array.add(2 + index);
        let text = match kind {
            0 => once_show_int(element),
            1 => once_show_float(*(array.add(2 + index).cast::<f64>())),
            2 => once_show_bool(element),
            _ => element as *mut c_char,
        };
        write_bytes(out, &mut position, CStr::from_ptr(text).to_bytes());
        index += 1;
    }
    write_bytes(out, &mut position, b"]");
    write_bytes(out, &mut position, b"\0");
    out.cast()
}

#[no_mangle]
pub unsafe extern "C" fn once_show_array_int(array: *const i64) -> *mut c_char {
    show_array(array, 0)
}

#[no_mangle]
pub unsafe extern "C" fn once_show_array_float(array: *const i64) -> *mut c_char {
    show_array(array, 1)
}

#[no_mangle]
pub unsafe extern "C" fn once_show_array_bool(array: *const i64) -> *mut c_char {
    show_array(array, 2)
}

#[no_mangle]
pub unsafe extern "C" fn once_show_array_text(array: *const i64) -> *mut c_char {
    show_array(array, 3)
}

/// Long enough for any Int or Float.
const SHOW_CAPACITY: usize = 32;

struct Text {
    bytes: [u8; SHOW_CAPACITY],
    length: usize,
}

impl Write for Text {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        let end = self.length + part.len();
        // Leaves room for the zero byte at the end
        if end >= SHOW_CAPACITY {
            return Err(fmt::Error);
        }
        self.bytes[self.length..end].copy_from_slice(part.as_bytes());
        self.length = end;
        Ok(())
    }
}

fn show(value: fmt::Arguments) -> *mut c_char {
    let mut text = Text { bytes: [0; SHOW_CAPACITY], length: 0 };
    unsafe {
        let copy: *mut u8 = malloc(SHOW_CAPACITY).cast();
        if text.write_fmt(value).is_err() || copy.is_null() {
            abort();
        }
        copy.copy_from_nonoverlapping(text.bytes.as_ptr(), SHOW_CAPACITY);
        copy.cast()
    }
}

#[cfg(not(windows))]
mod output {
    use core::ffi::{c_char, c_int, c_void, CStr};

    extern "C" {
        fn puts(text: *const c_char) -> c_int;
        fn fflush(stream: *mut c_void) -> c_int;
    }

    pub fn write_line(text: &CStr) {
        unsafe {
            puts(text.as_ptr());
            // A program that traps would lose text that is still in the buffer
            fflush(core::ptr::null_mut());
        }
    }
}

/// The C library would write text to a console in the system's code page and change line ends in files.
#[cfg(windows)]
mod output {
    use core::ffi::{c_void, CStr};
    use core::ptr::null_mut;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(id: u32) -> *mut c_void;
        fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
        fn WriteConsoleW(
            handle: *mut c_void, text: *const u16, length: u32, written: *mut u32, reserved: *mut c_void,
        ) -> i32;
        fn WriteFile(
            handle: *mut c_void, bytes: *const u8, length: u32, written: *mut u32, overlapped: *mut c_void,
        ) -> i32;
    }

    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;

    pub fn write_line(text: &CStr) {
        unsafe {
            let handle = GetStdHandle(STD_OUTPUT_HANDLE);
            let mut mode = 0;
            let is_console = GetConsoleMode(handle, &mut mode) != 0;
            for part in [text.to_bytes(), b"\n"] {
                if is_console {
                    write_console(handle, part);
                } else {
                    write_file(handle, part);
                }
            }
        }
    }

    unsafe fn write_file(handle: *mut c_void, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            let length = bytes.len().min(1 << 30) as u32;
            let mut written = 0;
            if WriteFile(handle, bytes.as_ptr(), length, &mut written, null_mut()) == 0 || written == 0 {
                return;
            }
            bytes = &bytes[written as usize..];
        }
    }

    unsafe fn write_console(handle: *mut c_void, bytes: &[u8]) {
        let mut units = [0u16; 512];
        let mut count = 0;
        for character in bytes.utf8_chunks().flat_map(|chunk| chunk.valid().chars()) {
            count += character.encode_utf16(&mut units[count..]).len();
            // The next character may need two units
            if count + 2 > units.len() {
                flush_console(handle, &units[..count]);
                count = 0;
            }
        }
        flush_console(handle, &units[..count]);
    }

    unsafe fn flush_console(handle: *mut c_void, mut units: &[u16]) {
        while !units.is_empty() {
            let mut written = 0;
            let length = units.len() as u32;
            if WriteConsoleW(handle, units.as_ptr(), length, &mut written, null_mut()) == 0 || written == 0 {
                return;
            }
            units = &units[written as usize..];
        }
    }
}
