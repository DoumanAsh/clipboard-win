#![cfg(windows)]

use clipboard_win::{Format, Getter, Setter, Clipboard, is_format_avail, types};
use clipboard_win::raw;
use clipboard_win::options::NoClear;
use clipboard_win::formats::{EnhMetaFile, Unicode, CF_ENHMETAFILE, CF_UNICODETEXT};

#[link(name = "gdi32", kind = "dylib")]
extern "system" {
    fn GetEnhMetaFileBits(hEMF: types::HENHMETAFILE, nSize: u32, lpData: *mut u8) -> u32;
}

#[link(name = "user32", kind = "dylib")]
extern "system" {
    fn GetGuiResources(hProcess: types::HANDLE, uiFlags: u32) -> u32;
}

extern "system" {
    fn GetCurrentProcess() -> types::HANDLE;
}

const GR_GDIOBJECTS: u32 = 0;
const ERROR_INVALID_DATA: i32 = 13;
const ERROR_INCORRECT_SIZE: i32 = 1462;
const ERROR_INSUFFICIENT_BUFFER: i32 = 122;

//Smallest picture: header record (with both extensions) and end of file record.
fn sample_emf() -> Vec<u8> {
    const HEADER: [u32; 27] = [
        1, //Type: EMR_HEADER
        108, //Size
        0, 0, 9, 9, //Bounds
        0, 0, 264, 264, //Frame
        0x464D4520, //Signature: " EMF"
        0x10000, //Version
        128, //Bytes
        2, //Records
        1, //Handles and Reserved
        0, //nDescription
        0, //offDescription
        0, //nPalEntries
        1920, 1080, //Device
        508, 286, //Millimeters
        0, //cbPixelFormat
        0, //offPixelFormat
        0, //bOpenGL
        508000, 285750, //Micrometers
    ];
    const EOF: [u32; 5] = [
        14, //Type: EMR_EOF
        20, //Size
        0, //nPalEntries
        16, //offPalEntries
        20, //SizeLast
    ];

    HEADER.iter().chain(EOF.iter()).flat_map(|value| value.to_le_bytes()).collect()
}

fn read_enh_metafile() -> Vec<u8> {
    let handle = raw::get_clipboard_data(CF_ENHMETAFILE).expect("Get metafile handle");
    let size = unsafe { GetEnhMetaFileBits(handle.as_ptr(), 0, core::ptr::null_mut()) };
    assert_ne!(size, 0);

    let mut out = vec![0u8; size as usize];
    let written = unsafe { GetEnhMetaFileBits(handle.as_ptr(), size, out.as_mut_ptr()) };
    assert_eq!(written, size);
    out
}

fn gdi_objects() -> u32 {
    unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) }
}

fn should_set_enh_metafile() {
    let emf = sample_emf();
    assert_eq!(emf.len(), 128);
    let metafile = raw::EnhMetafileInput::new(&emf).expect("Valid metafile");

    let _clip = Clipboard::new_attempts(10).expect("Open clipboard");
    EnhMetaFile.write_clipboard(&emf).expect("To set metafile");

    assert!(is_format_avail(CF_ENHMETAFILE));
    assert!(EnhMetaFile.is_format_avail());
    assert_eq!(read_enh_metafile(), emf);

    raw::set_string_with("metafile", NoClear).expect("Write text");
    EnhMetaFile.write_clipboard(&metafile).expect("To set validated metafile and clear text");

    assert!(!is_format_avail(CF_UNICODETEXT));
    assert_eq!(read_enh_metafile(), emf);
}

fn should_set_enh_metafile_without_clear() {
    let emf = sample_emf();
    let metafile = raw::EnhMetafileInput::new(&emf).expect("Valid metafile");

    let _clip = Clipboard::new_attempts(10).expect("Open clipboard");
    raw::empty().expect("Empty clipboard");
    raw::set_string_with("metafile", NoClear).expect("Write text");
    raw::set_enh_metafile_with(metafile, NoClear).expect("To set metafile");

    assert!(is_format_avail(CF_UNICODETEXT));
    assert!(is_format_avail(CF_ENHMETAFILE));
    assert_eq!(read_enh_metafile(), emf);

    let text: String = clipboard_win::get(Unicode).expect("Read text");
    assert_eq!(text, "metafile");
}

fn should_reject_invalid_enh_metafile_in_format_setter() {
    let _clip = Clipboard::new_attempts(10).expect("Open clipboard");
    raw::empty().expect("Empty clipboard");
    raw::set_string_with("unchanged", NoClear).expect("Write text");

    let error = EnhMetaFile.write_clipboard(&[]).expect_err("Empty data");
    assert_eq!(error.raw_code(), ERROR_INCORRECT_SIZE);

    let error = EnhMetaFile.write_clipboard(&[0u8; 128]).expect_err("Not a metafile");
    assert_eq!(error.raw_code(), ERROR_INVALID_DATA);

    //Invalid input is rejected before clipboard is emptied
    assert!(!is_format_avail(CF_ENHMETAFILE));
    let text: String = clipboard_win::get(Unicode).expect("Read text");
    assert_eq!(text, "unchanged");
}

fn should_delete_enh_metafile_on_failure() {
    let emf = sample_emf();
    let metafile = raw::EnhMetafileInput::new(&emf).expect("Valid metafile");

    //Clipboard is not open, so SetClipboardData fails after metafile is created.
    let _ = raw::set_enh_metafile_with(metafile, NoClear).expect_err("Clipboard is not open");
    let before = gdi_objects();
    for _ in 0..64 {
        let _ = raw::set_enh_metafile_with(metafile, NoClear).expect_err("Clipboard is not open");
    }
    assert_eq!(gdi_objects(), before);
}

fn should_get_enh_metafile() {
    let emf = sample_emf();

    let _clip = Clipboard::new_attempts(10).expect("Open clipboard");
    EnhMetaFile.write_clipboard(&emf).expect("To set metafile");

    let mut out = Vec::new();
    assert_eq!(raw::get_enh_metafile(&mut out, emf.len()).expect("To get metafile"), emf.len());
    assert_eq!(out, emf);

    //Appends to what is already there
    let mut out = vec![7u8; 3];
    assert_eq!(raw::get_enh_metafile(&mut out, usize::MAX).expect("To get metafile"), emf.len());
    assert_eq!(&out[..3], &[7u8; 3]);
    assert_eq!(&out[3..], &emf[..]);

    let mut out = Vec::new();
    assert_eq!(EnhMetaFile.read_clipboard(&mut out).expect("To get metafile"), emf.len());
    assert_eq!(out, emf);

    let out: Vec<u8> = clipboard_win::get(EnhMetaFile).expect("To get metafile");
    assert_eq!(out, emf);

    //Reading leaves metafile on clipboard
    assert!(is_format_avail(CF_ENHMETAFILE));
    assert_eq!(read_enh_metafile(), emf);
}

fn should_limit_get_enh_metafile() {
    let emf = sample_emf();

    let _clip = Clipboard::new_attempts(10).expect("Open clipboard");
    EnhMetaFile.write_clipboard(&emf).expect("To set metafile");

    let mut out = vec![7u8; 3];
    let error = raw::get_enh_metafile(&mut out, emf.len() - 1).expect_err("Larger than limit");
    assert_eq!(error.raw_code(), ERROR_INSUFFICIENT_BUFFER);
    assert_eq!(out, [7u8; 3]);

    let error = raw::get_enh_metafile(&mut out, 0).expect_err("Larger than limit");
    assert_eq!(error.raw_code(), ERROR_INSUFFICIENT_BUFFER);
    assert_eq!(out, [7u8; 3]);

    out.clear();
    assert_eq!(raw::get_enh_metafile(&mut out, emf.len()).expect("Exactly limit"), emf.len());
    assert_eq!(out, emf);
}

fn should_fail_get_enh_metafile_when_absent() {
    let _clip = Clipboard::new_attempts(10).expect("Open clipboard");
    raw::empty().expect("Empty clipboard");
    raw::set_string_with("no metafile", NoClear).expect("Write text");

    let mut out = vec![7u8; 3];
    raw::get_enh_metafile(&mut out, usize::MAX).expect_err("No metafile");
    assert_eq!(out, [7u8; 3]);
}

fn should_not_leak_on_get_enh_metafile() {
    let emf = sample_emf();

    let _clip = Clipboard::new_attempts(10).expect("Open clipboard");
    EnhMetaFile.write_clipboard(&emf).expect("To set metafile");

    let mut out = Vec::new();
    raw::get_enh_metafile(&mut out, usize::MAX).expect("To get metafile");
    let before = gdi_objects();
    for _ in 0..64 {
        out.clear();
        raw::get_enh_metafile(&mut out, usize::MAX).expect("To get metafile");
        let _ = raw::get_enh_metafile(&mut out, 0).expect_err("Larger than limit");
    }
    assert_eq!(gdi_objects(), before);
    assert_eq!(out, emf);
}

fn validation_error(data: &[u8]) -> i32 {
    match raw::EnhMetafileInput::new(data) {
        Ok(_) => panic!("Invalid metafile is accepted"),
        Err(error) => error.raw_code(),
    }
}

//Validation makes no system call, so clipboard is not opened.
#[test]
fn enh_metafile_should_validate() {
    let emf = sample_emf();

    let metafile = raw::EnhMetafileInput::new(&emf).expect("Valid metafile");
    assert_eq!(metafile.as_bytes(), &emf[..]);

    //Data past size stated by header is allowed
    let mut longer = emf.clone();
    longer.extend_from_slice(&[0u8; 4]);
    let metafile = raw::EnhMetafileInput::new(&longer).expect("Longer than header states");
    assert_eq!(metafile.as_bytes(), &longer[..]);

    assert_eq!(validation_error(&[]), ERROR_INCORRECT_SIZE);
    assert_eq!(validation_error(&emf[..87]), ERROR_INCORRECT_SIZE);
    assert_eq!(validation_error(&emf[..88]), ERROR_INCORRECT_SIZE);
    assert_eq!(validation_error(&emf[..127]), ERROR_INCORRECT_SIZE);

    let mut too_large = emf.clone();
    too_large[48..52].copy_from_slice(&129u32.to_le_bytes());
    assert_eq!(validation_error(&too_large), ERROR_INCORRECT_SIZE);

    assert_eq!(validation_error(&[0u8; 128]), ERROR_INVALID_DATA);

    let mut no_header = emf.clone();
    no_header[0] = 2;
    assert_eq!(validation_error(&no_header), ERROR_INVALID_DATA);

    let mut no_signature = emf.clone();
    no_signature[40] = b'W';
    assert_eq!(validation_error(&no_signature), ERROR_INVALID_DATA);

    //Windows metafile, starting with placeable header
    let mut wmf = vec![0u8; 128];
    wmf[..4].copy_from_slice(&0x9AC6CDD7u32.to_le_bytes());
    assert_eq!(validation_error(&wmf), ERROR_INVALID_DATA);
}

macro_rules! run {
    ($name:ident) => {
        println!("Clipboard test: {}...", stringify!($name));
        $name();
    }
}

#[test]
fn enh_metafile_should_work() {
    run!(should_set_enh_metafile);
    run!(should_set_enh_metafile_without_clear);
    run!(should_reject_invalid_enh_metafile_in_format_setter);
    run!(should_delete_enh_metafile_on_failure);
    run!(should_get_enh_metafile);
    run!(should_limit_get_enh_metafile);
    run!(should_fail_get_enh_metafile_when_absent);
    run!(should_not_leak_on_get_enh_metafile);
}
