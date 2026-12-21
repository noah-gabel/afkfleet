//! The gate an azalea version passes before afkfleet may pin it (ADR-0055, Z3): what only
//! azalea can get right, checked on raw bytes, before a line of fleet-mc is ported.
//!
//! Every expected number and byte is vanilla's own, never taken from azalea: read from 26.4's
//! server jar (`Relative`, `ServerboundPlayerActionPacket.Action`, `SignTextSlot`, the data
//! generator's `version.json`) or recorded from its server. 26.4.1 changed none of them but
//! the protocol's number (ADR-0055's amendment of 2026-12-18).

use std::io::Cursor;

use azalea::{
    BlockPos, Vec3,
    block::{BlockState, BlockTrait, fluid_state::FluidKind},
    buf::{AzBuf, Ctx},
    core::direction::Direction,
    entity::{
        Attributes, FluidOnEyes, Physics, Pose, dimensions::calculate_dimensions,
        effects::ActiveEffects, mining::get_mine_progress,
    },
    protocol::{
        common::{movements::RelativeMovements, sign_text_slot::SignTextSlot},
        packets::{
            PROTOCOL_VERSION, VERSION_NAME,
            game::{
                ClientboundCommands, ClientboundOpenSignEditor, ClientboundPlayerPosition,
                ServerboundPlayerAction, ServerboundSignUpdate, c_commands::NodeType,
                s_player_action::Action,
            },
        },
    },
    registry::{
        builtin::{BlockKind, EntityKind, ItemKind},
        item::ItemStack,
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
fn the_version_is_minecraft_26_4_1() {
    assert_eq!((VERSION_NAME, PROTOCOL_VERSION), ("26.4.1", 779));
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

/// The commands at the top of a tree.
fn commands(tree: &ClientboundCommands) -> Vec<&str> {
    let entry = |index: u32| tree.entries.get(index as usize);
    entry(tree.root_index)
        .expect("the root is in the tree")
        .children
        .iter()
        .map(|child| match entry(*child).map(|entry| &entry.node_type) {
            Some(NodeType::Literal { id }) => id.as_str(),
            other => panic!("a command is a literal, not {other:?}"),
        })
        .collect()
}

/// The command tree `/a <x>` and `/me <action>`, with `argument` as the type of `x`.
fn tree(argument: &[u8]) -> Vec<u8> {
    [
        // Five nodes; the root has two commands.
        &[5, 0, 2, 1, 3][..],
        // /a, and its argument x of the type under test
        &[1, 1, 2, 1, b'a'],
        &[6, 0, 1, b'x'],
        argument,
        // /me, and its argument action of the type `message`
        &[1, 1, 4, 2, b'm', b'e'],
        b"\x06\x00\x06action\x21",
        // The root is node 0.
        &[0],
    ]
    .concat()
}

/// fleet-mc refuses `/me` and its like where a server wants them signed, and knows them by
/// this tree (ADR-0020, S2). Vanilla 26.4 sends a payload for these argument types, which an
/// operator's tree holds; azalea's release 0.17.0 skips it, so the rest of the tree is read
/// shifted. Not here: `pattern` (41), which azalea's main misreads too.
#[test]
fn a_command_tree_is_read_past_every_argument_with_a_payload() {
    let arguments: [(&str, &[u8]); 10] = [
        // No payload, as a control
        ("word", &[62]),
        // Whether whole numbers mean a block's centre
        ("vec3", &[61, 1]),
        ("vec2", &[60, 0]),
        // Which bounds follow (here the least), and the bound
        ("time", &[58, 1, 0, 0, 0, 0]),
        // The context's number
        ("loot_table", &[32, 0]),
        ("loot_predicate", &[31, 0]),
        ("loot_modifier", &[30, 0]),
        ("context_float_provider", &[7, 0]),
        ("context_int_provider", &[8, 0]),
        ("slot_source", &[50, 0]),
    ];

    let misread: Vec<_> = arguments
        .iter()
        .filter(|(_, argument)| {
            let bytes = tree(argument);
            let mut cursor = Cursor::new(bytes.as_slice());
            !ClientboundCommands::azalea_read(Ctx::default(), &mut cursor).is_ok_and(|read| {
                cursor.position() == bytes.len() as u64
                    && read.entries.len() == 5
                    && read.root_index == 0
                    && commands(&read) == ["a", "me"]
            })
        })
        .map(|(name, _)| *name)
        .collect();

    assert_eq!(misread, Vec::<&str>::new());
}

/// How much of `block` a player on the ground breaks in one tick with `item` in hand.
fn progress(block: BlockKind, item: ItemKind) -> f32 {
    let block: &dyn BlockTrait = BlockState::from(block).to_trait();
    let mut physics = Physics::new(
        &calculate_dimensions(EntityKind::Player, Pose::Standing),
        Vec3::new(0.5, 64.0, 0.5),
    );
    physics.set_on_ground(true);
    get_mine_progress(
        block,
        &ItemStack::new(item, 1),
        &FluidOnEyes::new(FluidKind::Empty),
        &physics,
        &Attributes::new(EntityKind::Player),
        &ActiveEffects::default(),
    )
}

/// The bot tells the server that a block is broken once azalea's own count of its progress
/// reaches 1, so a count that stays at 0 mines forever (found live on 26.4, P17.18). azalea's
/// release 0.17.0 leaves every tool's lists of blocks empty and takes a tool's missing speed for 0
/// where vanilla's is 1; a bare hand still mines.
///
/// Vanilla's rule: the tool's speed for the block (1 without one), over the block's
/// hardness, over 30 with the right tool and 100 without.
#[test]
fn a_block_is_mined_at_vanillas_speed() {
    let cases = [
        // A bare hand, as a control: hardness 0.5, no tool needed
        (
            "dirt, by hand",
            BlockKind::Dirt,
            ItemKind::Air,
            1.0 / 0.5 / 30.0,
        ),
        // The right tool: speed 2 and hardness 2, speed 6 and hardness 1.5
        (
            "cobblestone",
            BlockKind::Cobblestone,
            ItemKind::WoodenPickaxe,
            2.0 / 2.0 / 30.0,
        ),
        (
            "stone",
            BlockKind::Stone,
            ItemKind::IronPickaxe,
            6.0 / 1.5 / 30.0,
        ),
        // A tool whose rules don't name the block, at its own speed of 1
        (
            "dirt, with a pickaxe",
            BlockKind::Dirt,
            ItemKind::IronPickaxe,
            1.0 / 0.5 / 30.0,
        ),
    ];

    let wrong: Vec<_> = cases
        .iter()
        .map(|(name, block, item, vanilla)| (*name, progress(*block, *item), *vanilla))
        .filter(|(_, azalea, vanilla)| (azalea - vanilla).abs() > 1e-6)
        .collect();

    assert_eq!(wrong, []);
}
