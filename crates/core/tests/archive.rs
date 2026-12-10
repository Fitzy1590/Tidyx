use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use tidyx_core::archive::*;

fn zip_with(path: &Path, files: &[(&str, &[u8])]) {
    let mut z = zip::ZipWriter::new(File::create(path).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    for (n, b) in files {
        z.start_file(*n, o).unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap();
}

fn tar_with(path: &Path, files: &[(&str, &[u8], tar::EntryType)], gz: bool) {
    let mut buf = Vec::new();
    {
        let mut b = tar::Builder::new(&mut buf);
        for (n, data, ty) in files {
            let mut h = tar::Header::new_gnu();
            let name = n.as_bytes();
            h.as_gnu_mut().unwrap().name[..name.len()].copy_from_slice(name); // raw: bypasses the builder's `..` check
            h.set_size(data.len() as u64);
            h.set_entry_type(*ty);
            h.set_mode(0o644);
            if ty.is_symlink() {
                h.set_link_name("/etc/passwd").unwrap();
            }
            h.set_cksum();
            b.append(&h, *data).unwrap();
        }
        b.finish().unwrap();
    }
    let out = if gz {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        e.write_all(&buf).unwrap();
        e.finish().unwrap()
    } else {
        buf
    };
    fs::write(path, out).unwrap();
}

#[test]
fn zip_roundtrip_and_detect_by_content() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("noext"); // no extension on purpose
    zip_with(&a, &[("dir/a.txt", b"hello"), ("b.txt", b"xy")]);
    assert_eq!(detect(&a).unwrap(), Format::Zip);
    let out = d.path().join("out");
    let r = extract(&a, &out, None).unwrap();
    assert_eq!((r.files, r.bytes), (2, 7));
    assert_eq!(fs::read_to_string(out.join("dir/a.txt")).unwrap(), "hello");
}

#[test]
fn zip_slip_aborts_before_any_write() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("evil.zip");
    zip_with(&a, &[("ok.txt", b"fine"), ("../evil.txt", b"pwn")]);
    let out = d.path().join("out/inner");
    let e = extract(&a, &out, None).unwrap_err();
    assert_eq!(e.code, "unsafe_path");
    assert!(!d.path().join("out/evil.txt").exists());
    assert!(!out.join("ok.txt").exists(), "nothing written when any entry is unsafe");
}

#[test]
fn tar_slip_and_symlinks() {
    use tar::EntryType::{Regular, Symlink};
    let d = tempfile::tempdir().unwrap();
    let evil = d.path().join("evil.tar");
    tar_with(&evil, &[("../evil.txt", b"pwn", Regular)], false);
    assert_eq!(extract(&evil, &d.path().join("o1"), None).unwrap_err().code, "unsafe_path");
    assert!(!d.path().join("evil.txt").exists());

    let links = d.path().join("links.tar");
    tar_with(&links, &[("f.txt", b"data", Regular), ("lnk", b"", Symlink)], false);
    let out = d.path().join("o2");
    let r = extract(&links, &out, None).unwrap();
    assert_eq!((r.files, r.skipped_links), (1, 1));
    assert!(!out.join("lnk").exists());
}

#[test]
fn tar_gz_detected_and_extracted() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("x.bin");
    tar_with(&a, &[("p/one.txt", b"1", tar::EntryType::Regular)], true);
    assert_eq!(detect(&a).unwrap(), Format::TarGz);
    let (_, items) = list(&a, None).unwrap();
    assert_eq!(items[0].path, "p/one.txt");
    extract(&a, &d.path().join("o"), None).unwrap();
    assert_eq!(fs::read_to_string(d.path().join("o/p/one.txt")).unwrap(), "1");
}

#[test]
fn plain_gz_extracts_single_file() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("notes.txt.gz");
    let mut e = flate2::write::GzEncoder::new(File::create(&a).unwrap(), flate2::Compression::fast());
    e.write_all(b"just text").unwrap();
    e.finish().unwrap();
    assert_eq!(detect(&a).unwrap(), Format::Gz);
    let (_, items) = list(&a, None).unwrap();
    assert_eq!((items[0].path.as_str(), items[0].size), ("notes.txt", 9));
    extract(&a, &d.path().join("o"), None).unwrap();
    assert_eq!(fs::read_to_string(d.path().join("o/notes.txt")).unwrap(), "just text");
}

#[test]
fn sevenz_roundtrip() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    fs::create_dir_all(src.join("sub")).unwrap();
    fs::write(src.join("a.txt"), "alpha").unwrap();
    fs::write(src.join("sub/b.txt"), "beta!").unwrap();
    let a = d.path().join("t.7z");
    sevenz_rust::compress_to_path(&src, &a).unwrap();
    assert_eq!(detect(&a).unwrap(), Format::SevenZ);
    let out = d.path().join("o");
    let r = extract(&a, &out, None).unwrap();
    assert_eq!(r.files, 2);
    assert_eq!(fs::read_to_string(out.join("sub/b.txt")).unwrap(), "beta!");
}

fn dir_rec(name: &[u8], lba: u32, size: u32, dir: bool) -> Vec<u8> {
    let mut len = 33 + name.len();
    len += len % 2;
    let mut r = vec![0u8; len];
    r[0] = len as u8;
    r[2..6].copy_from_slice(&lba.to_le_bytes());
    r[10..14].copy_from_slice(&size.to_le_bytes());
    r[25] = if dir { 2 } else { 0 };
    r[32] = name.len() as u8;
    r[33..33 + name.len()].copy_from_slice(name);
    r
}

#[test]
fn iso_synthetic_image() {
    let mut img = vec![0u8; 2048 * 22];
    img[16 * 2048] = 1;
    img[16 * 2048 + 1..16 * 2048 + 6].copy_from_slice(b"CD001");
    let root = dir_rec(&[0], 18, 2048, true);
    img[16 * 2048 + 156..16 * 2048 + 156 + 34].copy_from_slice(&root[..34]);
    let put = |img: &mut Vec<u8>, sector: usize, recs: &[Vec<u8>]| {
        let mut o = sector * 2048;
        for r in recs {
            img[o..o + r.len()].copy_from_slice(r);
            o += r.len();
        }
    };
    put(&mut img, 18, &[dir_rec(&[0], 18, 2048, true), dir_rec(&[1], 18, 2048, true), dir_rec(b"HELLO.TXT;1", 19, 5, false), dir_rec(b"SUB", 20, 2048, true)]);
    put(&mut img, 20, &[dir_rec(&[0], 20, 2048, true), dir_rec(&[1], 18, 2048, true), dir_rec(b"A.BIN;1", 21, 3, false)]);
    img[19 * 2048..19 * 2048 + 5].copy_from_slice(b"hello");
    img[21 * 2048..21 * 2048 + 3].copy_from_slice(&[1, 2, 3]);
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("disc.img");
    fs::write(&a, img).unwrap();
    assert_eq!(detect(&a).unwrap(), Format::Iso);
    let (_, items) = list(&a, None).unwrap();
    let names: Vec<_> = items.iter().map(|i| i.path.as_str()).collect();
    assert_eq!(names, ["HELLO.TXT", "SUB", "SUB/A.BIN"]);
    extract(&a, &d.path().join("o"), None).unwrap();
    assert_eq!(fs::read_to_string(d.path().join("o/HELLO.TXT")).unwrap(), "hello");
    assert_eq!(fs::read(d.path().join("o/SUB/A.BIN")).unwrap(), [1, 2, 3]);
}

#[test]
fn unknown_file_is_unsupported() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("x.dat");
    fs::write(&f, b"plain text file").unwrap();
    assert_eq!(detect(&f).unwrap_err().code, "unsupported");
}

fn fixture(n: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(n)
}

#[test]
fn rar_lists_and_extracts_real_fixture() {
    // fixture from the `unrar` crate's test data (MIT)
    let a = fixture("version.rar");
    assert_eq!(detect(&a).unwrap(), Format::Rar);
    let (_, items) = list(&a, None).unwrap();
    println!("{items:?}");
    let d = tempfile::tempdir().unwrap();
    let r = extract(&a, d.path(), None).unwrap();
    assert_eq!(r.files as usize, items.iter().filter(|i| !i.is_dir).count());
    assert!(r.files > 0);
}

#[test]
fn rar_encrypted_needs_password() {
    let a = fixture("crypted.rar");
    let d = tempfile::tempdir().unwrap();
    assert!(extract(&a, d.path(), None).is_err());
}
