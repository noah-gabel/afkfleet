//! Which zips are read, and what's kept of them.

use rstest::rstest;

use super::assets;
use crate::made_up::{Entry, Zip, blocks};
use crate::zip::Fault;
use crate::{Assets, JarIdentity, ZipError};

const NAME: &str = "assets/minecraft/blockstates/stone.json";
const KEPT: &str = "blockstates/stone.json";

fn unpack(zip: &[u8]) -> Result<Assets, ZipError> {
    JarIdentity::made_up(zip).check(zip).unwrap().unpack()
}

/// The end record's fields, from its start.
const END: usize = 22;

#[test]
fn only_what_the_live_view_needs_is_kept() {
    let kept: Vec<_> = [
        NAME,
        "assets/minecraft/models/block/stone.json",
        "assets/minecraft/textures/block/stone.png",
        "assets/minecraft/textures/block/stone.png.mcmeta",
        "assets/minecraft/textures/entity/chest/normal.png",
        "assets/minecraft/models/item/stone.json",
        "assets/other/blockstates/stone.json",
        "net/minecraft/client/Main.class",
        "assets/minecraft/blockstates/",
    ]
    .into_iter()
    .fold(Zip::default(), |zip, name| zip.file(name, b"{}"))
    .build();

    let assets = unpack(&kept).unwrap();

    let names: Vec<_> = assets.files().iter().map(|(name, ..)| name).collect();
    assert_eq!(
        names,
        [KEPT, "models/block/stone.json", "textures/block/stone.png"]
    );
}

#[test]
fn a_file_is_read_stored_or_deflated() {
    for entry in [Entry::new(NAME, b"{ }"), Entry::stored(NAME, b"{ }")] {
        let mut zip = Zip::default();
        zip.add(&entry);

        let mut left = 3;
        let content = assets(&zip.build()).files().content(KEPT, &mut left);

        assert_eq!(content, Ok(Some(b"{ }".to_vec())));
        assert_eq!(left, 0);
    }
}

#[test]
fn a_file_that_isnt_there_costs_nothing() {
    let mut left = 5;
    let content = assets(&blocks().build()).files().content("no", &mut left);

    assert_eq!((content, left), (Ok(None), 5));
}

#[rstest]
#[case::smaller_than_it_says(Entry { size: 9, ..Entry::new(NAME, b"12345678") })]
#[case::larger_than_it_says(Entry { size: 7, ..Entry::new(NAME, b"12345678") })]
#[case::no_deflate(Entry { packed: vec![0xff; 9], ..Entry::new(NAME, b"12345678") })]
#[case::cut_off(Entry { packed: vec![], ..Entry::new(NAME, b"12345678") })]
#[case::stored_and_smaller(Entry { size: 9, ..Entry::stored(NAME, b"12345678") })]
fn a_file_whose_content_isnt_what_it_says_is_unreadable(#[case] entry: Entry<'_>) {
    let mut zip = Zip::default();
    zip.add(&entry);

    let content = assets(&zip.build()).files().content(KEPT, &mut 100);

    assert_eq!(content, Err(Fault::Unreadable));
}

#[rstest]
#[case::encrypted(Entry { flags: 1, ..Entry::new(NAME, b"{}") })]
#[case::an_unknown_method(Entry { method: 12, ..Entry::new(NAME, b"{}") })]
#[case::another_name_before_it(Entry {
    header_name: "assets/minecraft/blockstates/stome.json",
    ..Entry::new(NAME, b"{}")
})]
fn a_needed_file_of_another_kind_ends_the_reading(#[case] entry: Entry<'_>) {
    let mut zip = Zip::default();
    zip.add(&entry);

    assert_eq!(unpack(&zip.build()).unwrap_err(), ZipError::Damaged);
}

#[test]
fn a_needed_file_thats_there_twice_ends_the_reading() {
    let zip = Zip::default().file(NAME, b"{}").file(NAME, b"[]").build();

    assert_eq!(unpack(&zip).unwrap_err(), ZipError::Twice);
}

/// A change to one part of a whole zip, by where it is from the end.
#[rstest]
#[case::no_end_record(END, 0)]
#[case::of_several_parts(END - 4, 1)]
#[case::its_directory_in_another_part(END - 6, 1)]
#[case::fewer_files_here(END - 8, 1)]
#[case::the_directory_longer(END - 12, 1)]
#[case::the_directory_elsewhere(END - 16, 1)]
#[case::a_comment_that_isnt_there(END - 20, 1)]
fn a_zip_of_another_shape_isnt_read(#[case] from_the_end: usize, #[case] add: u8) {
    let mut zip = blocks().build();
    let at = zip.len() - from_the_end;
    zip[at] = if add == 0 { 0 } else { zip[at] + add };

    assert_eq!(unpack(&zip).unwrap_err(), ZipError::Damaged);
}

#[test]
fn a_zip_with_something_before_or_behind_it_isnt_read() {
    let zip = blocks().build();

    let behind = [&zip[..], b"x"].concat();
    let before = [b"x", &zip[..]].concat();

    assert_eq!(unpack(&behind).unwrap_err(), ZipError::Damaged);
    assert_eq!(unpack(&before).unwrap_err(), ZipError::Damaged);
    assert_eq!(unpack(b"").unwrap_err(), ZipError::Damaged);
    assert_eq!(unpack(&vec![0; 100_000]).unwrap_err(), ZipError::Damaged);
}

#[test]
fn a_zip_in_the_comment_of_another_isnt_read_in_its_place() {
    let inner = Zip::default().file(NAME, b"inner").build();
    let mut outer = Zip::default().file(NAME, b"outer").build();
    let length = outer.len();
    outer[length - 2..].copy_from_slice(&u16::try_from(inner.len()).unwrap().to_le_bytes());
    outer.extend(&inner);

    // The last end record is the inner's, whose directory doesn't end where it begins; the
    // outer's own is whole, comment and all.
    let content = unpack(&outer).unwrap().files().content(KEPT, &mut 100);

    assert_eq!(content, Ok(Some(b"outer".to_vec())));
}

#[test]
fn a_file_that_reaches_into_the_directory_isnt_read() {
    let mut zip = Zip::default().file(NAME, b"{}").build();
    // Its packed size in the directory, one more than there is before it.
    let directory = zip.len() - END - (46 + NAME.len() + 2);
    zip[directory + 20] += 1;

    assert_eq!(unpack(&zip).unwrap_err(), ZipError::Damaged);
}
