//! The gate an azalea version passes before afkfleet may pin it (ADR-0055, Z3): what only
//! azalea can get right, checked on raw bytes, before a line of fleet-mc is ported.
//!
//! Every expected number and byte is vanilla 26.4's own: read from its server jar
//! (`Relative`, `ServerboundPlayerActionPacket.Action`, `SignTextSlot`, the data
//! generator's `version.json`) or recorded from its server, never taken from azalea.

use std::io::Cursor;

use azalea::{
    BlockPos, Vec3,
    buf::{AzBuf, Ctx},
    core::direction::Direction,
    protocol::{
        common::{movements::RelativeMovements, sign_text_slot::SignTextSlot},
        packets::{
            PROTOCOL_VERSION, VERSION_NAME,
            game::{
                ClientboundOpenSignEditor, ClientboundPlayerPosition, ServerboundPlayerAction,
                ServerboundSignUpdate, s_player_action::Action,
            },
        },
    },
};

/// Reads a packet's fields and checks that nothing is left over.
fn read<T: AzBuf>(bytes: &[u8]) -> T {
    let mut cursor = Cursor::new(bytes);
    let value = T::azalea_read(Ctx::default(), &mut cursor).expect("the bytes are readable");
    assert_eq!(cursor.position(), bytes.len() as u64, "bytes left over");
    value
}

/// Writes a packet's fields.
fn write(value: &impl AzBuf) -> Vec<u8> {
    let mut bytes = Vec::new();
    value
        .azalea_write(Ctx::default(), &mut bytes)
        .expect("writing to a Vec succeeds");
    bytes
}

/// The names of the flags that are set, in vanilla's order.
fn names(flags: &RelativeMovements) -> Vec<&'static str> {
    [
        ("x", flags.x),
        ("y", flags.y),
        ("z", flags.z),
        ("y_rot", flags.y_rot),
        ("x_rot", flags.x_rot),
        ("delta_x", flags.delta_x),
        ("delta_y", flags.delta_y),
        ("delta_z", flags.delta_z),
        ("rotate_delta", flags.rotate_delta),
    ]
    .into_iter()
    .filter_map(|(name, set)| set.then_some(name))
    .collect()
}

#[test]
fn the_version_is_minecraft_26_4() {
    assert_eq!((VERSION_NAME, PROTOCOL_VERSION), ("26.4", 778));
}

/// The actions azalea's own mining sends, and the ones fleet-mc sends through azalea's enum.
/// Not here: swapping hands. azalea 0.17.0 lacks vanilla's `CANCEL_USE_ITEM` (7), so its
/// "swap" (7) means "cancel use" to a server, which expects 8. azalea never sends it
/// itself, so fleet-mc writes that one packet on its own, with its own test.
#[test]
fn player_actions_are_written_with_vanillas_numbers() {
    let written = [
        Action::StartDestroyBlock,
        Action::AbortDestroyBlock,
        Action::StopDestroyBlock,
        Action::DropAllItems,
        Action::DropItem,
        Action::ReleaseUseItem,
    ]
    .map(|action| {
        write(&ServerboundPlayerAction {
            action,
            pos: BlockPos::new(0, 0, 0),
            direction: Direction::Down,
            seq: 0,
        })
    });

    // The action, the packed block, the face and the sequence number.
    let expected = [0, 2, 3, 4, 5, 6].map(|number| {
        let mut bytes = vec![0; 11];
        bytes[0] = number;
        bytes
    });
    assert_eq!(written, expected);
}

/// Every flag alone: vanilla packs flag n as `1 << n` of one big-endian int.
#[test]
fn each_relative_flag_is_read_from_vanillas_bit() {
    let read: Vec<_> = (0..9)
        .map(|bit| names(&read((1_i32 << bit).to_be_bytes().as_slice())))
        .collect();

    assert_eq!(
        read,
        [
            ["x"],
            ["y"],
            ["z"],
            ["y_rot"],
            ["x_rot"],
            ["delta_x"],
            ["delta_y"],
            ["delta_z"],
            ["rotate_delta"],
        ]
    );
}

/// The flag bytes a vanilla 26.4 server sent, for the teleports that caused them.
#[test]
fn recorded_relative_flags_are_read_as_vanilla_meant_them() {
    let recorded: [([u8; 4], &[&str]); 9] = [
        // tp, absolute
        ([0, 0, 0, 0x00], &[]),
        // Getting into a minecart; tp without a rotation
        ([0, 0, 0, 0x18], &["y_rot", "x_rot"]),
        // tp ~ for x, for y, for z
        ([0, 0, 0, 0x21], &["x", "delta_x"]),
        ([0, 0, 0, 0x42], &["y", "delta_y"]),
        ([0, 0, 0, 0x84], &["z", "delta_z"]),
        // tp ~ for the yaw alone, for the pitch alone
        ([0, 0, 0, 0x08], &["y_rot"]),
        ([0, 0, 0, 0x10], &["x_rot"]),
        // Into the Nether
        (
            [0, 0, 0, 0xf8],
            &["y_rot", "x_rot", "delta_x", "delta_y", "delta_z"],
        ),
        // Getting out of a minecart
        (
            [0, 0, 1, 0xf8],
            &[
                "y_rot",
                "x_rot",
                "delta_x",
                "delta_y",
                "delta_z",
                "rotate_delta",
            ],
        ),
    ];

    let read: Vec<_> = recorded
        .iter()
        .map(|(bytes, _)| names(&read(bytes)))
        .collect();

    let expected: Vec<_> = recorded.iter().map(|(_, meant)| meant.to_vec()).collect();
    assert_eq!(read, expected);
}

/// A whole packet as the server sent it when a bot got out of a minecart.
#[test]
fn a_recorded_dismount_is_read_whole() {
    let mut bytes = vec![0x2a];
    for coordinate in [103.5_f64, -60.0, 202.5] {
        bytes.extend(coordinate.to_be_bytes());
    }
    // No velocity, no rotation: both are relative.
    bytes.extend([0; 24 + 8]);
    bytes.extend([0, 0, 1, 0xf8]);

    let packet: ClientboundPlayerPosition = read(&bytes);

    assert_eq!(packet.id, 42);
    assert_eq!(packet.change.pos, Vec3::new(103.5, -60.0, 202.5));
    assert_eq!(
        names(&packet.relative),
        [
            "y_rot",
            "x_rot",
            "delta_x",
            "delta_y",
            "delta_z",
            "rotate_delta"
        ]
    );
}

/// The sign's side is an enum now (back 0, front 1) and comes last.
#[test]
fn sign_packets_have_vanillas_layout() {
    let pos = BlockPos::new(0, 0, 0);

    let opened: ClientboundOpenSignEditor = read(&[0, 0, 0, 0, 0, 0, 0, 0, 1]);
    let answered = write(&ServerboundSignUpdate {
        pos,
        lines: ["a", "", "", "b"].map(String::from),
        slot: SignTextSlot::Front,
    });

    assert_eq!((opened.pos, opened.slot), (pos, SignTextSlot::Front));
    assert_eq!(
        answered,
        [0, 0, 0, 0, 0, 0, 0, 0, 1, b'a', 0, 0, 1, b'b', 1]
    );
}
