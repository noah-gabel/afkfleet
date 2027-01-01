//! What the live view asks of a block state: whether one sees through it, whether the sky does,
//! whether a server's anti-xray may hide something behind it, and its name (Plan.md P18.9;
//! ADR-0076, F10).
//!
//! **In doubt every answer hides:** a state that's open wrongly shows a server's made-up ores,
//! one that's closed wrongly hides a little too much. So what fills its cube is open only if
//! it's in [`is_see_through`]'s list, and what a new version of Minecraft adds is closed until
//! somebody looked at it. The tests hold every state of the version against what Paper calls
//! solid in it.

use std::collections::BTreeMap;

use azalea::block::BlockState;
use azalea::core::aabb::Aabb;
use azalea::physics::collision::BlockWithShape as _;
use azalea::registry::builtin::{BlockEntityKind, BlockKind};
use fleet_core::live_view::{Name, OutlineBox};

/// Into how many parts a side of a block is cut to see what of it is covered from above: no
/// shape of Minecraft's is finer than a sixteenth there, but for a few plants' offsets.
const PARTS: u8 = 16;
/// How many of its 256 parts a block leaves free at least, seen from above, for one to see past
/// it: a quarter. A fence and a ladder do, a chest's narrow rim doesn't.
const PAST: usize = 64;

/// Whether one sees through this block though it fills its cube, or a plant that's drawn as if
/// it did. None of them is solid to Paper's anti-xray: not a trial spawner or a vault, which
/// one sees through too.
const fn is_see_through(kind: BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Glass
            | BlockKind::TintedGlass
            | BlockKind::WhiteStainedGlass
            | BlockKind::OrangeStainedGlass
            | BlockKind::MagentaStainedGlass
            | BlockKind::LightBlueStainedGlass
            | BlockKind::YellowStainedGlass
            | BlockKind::LimeStainedGlass
            | BlockKind::PinkStainedGlass
            | BlockKind::GrayStainedGlass
            | BlockKind::LightGrayStainedGlass
            | BlockKind::CyanStainedGlass
            | BlockKind::PurpleStainedGlass
            | BlockKind::BlueStainedGlass
            | BlockKind::BrownStainedGlass
            | BlockKind::GreenStainedGlass
            | BlockKind::RedStainedGlass
            | BlockKind::BlackStainedGlass
            | BlockKind::OakLeaves
            | BlockKind::SpruceLeaves
            | BlockKind::BirchLeaves
            | BlockKind::JungleLeaves
            | BlockKind::AcaciaLeaves
            | BlockKind::CherryLeaves
            | BlockKind::DarkOakLeaves
            | BlockKind::PaleOakLeaves
            | BlockKind::MangroveLeaves
            | BlockKind::AzaleaLeaves
            | BlockKind::FloweringAzaleaLeaves
            | BlockKind::OrangePoplarLeaves
            | BlockKind::RedPoplarLeaves
            | BlockKind::YellowPoplarLeaves
            | BlockKind::CopperGrate
            | BlockKind::ExposedCopperGrate
            | BlockKind::WeatheredCopperGrate
            | BlockKind::OxidizedCopperGrate
            | BlockKind::WaxedCopperGrate
            | BlockKind::WaxedExposedCopperGrate
            | BlockKind::WaxedWeatheredCopperGrate
            | BlockKind::WaxedOxidizedCopperGrate
            | BlockKind::Ice
            | BlockKind::FrostedIce
            | BlockKind::SlimeBlock
            | BlockKind::HoneyBlock
            | BlockKind::Spawner
            | BlockKind::Barrier
            | BlockKind::Beacon
            | BlockKind::MangroveRoots
            | BlockKind::Cobweb
            | BlockKind::KelpPlant
            | BlockKind::FireflyBush
            | BlockKind::SweetBerryBush
            | BlockKind::Wheat
    )
}

/// Whether the open space goes through a block in this state
/// ([`Scene::is_open`](fleet_core::live_view::Scene::is_open) says what hangs on it).
pub(super) fn is_open(state: BlockState) -> bool {
    match state.as_block_kind() {
        BlockKind::Water | BlockKind::BubbleColumn => true,
        // One sees nothing through the first. The others leave a slit of a sixteenth above them
        // that shows nothing of what's under them.
        BlockKind::Lava | BlockKind::Farmland | BlockKind::DirtPath => false,
        kind if is_see_through(kind) => true,
        _ => !may_hide(state) && !fills_its_cube(state),
    }
}

/// Whether the sky's light falls on below a block in this state, which [`is_open`]: through it,
/// or past it where it leaves enough free.
pub(super) fn lets_sky_through(state: BlockState) -> bool {
    match state.as_block_kind() {
        BlockKind::Water | BlockKind::BubbleColumn => true,
        kind => is_see_through(kind) || leaves_free(state) >= PAST,
    }
}

/// Whether a server's anti-xray may call this state solid, and so hide what's behind it: at
/// least whatever Paper does. Where such a block goes, what's behind it isn't to be believed
/// before the server had the time to tell it ([`Openings`](super::openings::Openings)).
pub(super) fn may_hide(state: BlockState) -> bool {
    // Soul sand and mud are solid to vanilla though one sinks into them, and still lava where
    // the server says so.
    state.is_collision_shape_full()
        || matches!(
            state.as_block_kind(),
            BlockKind::SoulSand | BlockKind::Mud | BlockKind::Lava
        )
}

/// Whether a block in this state hides what's behind it, whatever was there before.
pub(super) fn closes(state: BlockState) -> bool {
    may_hide(state) && !is_see_through(state.as_block_kind())
}

/// Whether what's behind a block may come to light as `old` becomes `new`.
pub(super) fn opens(old: BlockState, new: BlockState) -> bool {
    may_hide(old) && !closes(new)
}

fn outline(state: BlockState) -> Vec<Aabb> {
    state.base_outline_shape().to_aabbs()
}

fn fills_its_cube(state: BlockState) -> bool {
    outline(state).iter().any(|one| {
        let low = [one.min.x, one.min.y, one.min.z];
        let high = [one.max.x, one.max.y, one.max.z];
        low.iter().all(|edge| *edge <= 0.0) && high.iter().all(|edge| *edge >= 1.0)
    })
}

/// How many of its 256 parts a block leaves free, seen from above.
fn leaves_free(state: BlockState) -> usize {
    let boxes = outline(state);
    let middle = |part: u8| (f64::from(part) + 0.5) / f64::from(PARTS);
    let is_free = |x: f64, z: f64| {
        !boxes
            .iter()
            .any(|one| one.min.x <= x && x <= one.max.x && one.min.z <= z && z <= one.max.z)
    };
    (0..PARTS)
        .flat_map(|x| (0..PARTS).map(move |z| (middle(x), middle(z))))
        .filter(|(x, z)| is_free(*x, *z))
        .count()
}

/// A state as Minecraft writes it, its properties in order, with its outline.
pub(super) fn name(state: BlockState) -> Option<Name> {
    let properties = state.property_map();
    let sorted: BTreeMap<_, _> = properties.iter().collect();
    let written: Vec<String> = sorted
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    let id = state.to_trait().id();
    let text = if written.is_empty() {
        format!("minecraft:{id}")
    } else {
        format!("minecraft:{id}[{}]", written.join(","))
    };
    let boxes = outline(state).into_iter().filter_map(|one| {
        OutlineBox::between(
            [one.min.x, one.min.y, one.min.z],
            [one.max.x, one.max.y, one.max.z],
        )
    });
    Name::of_state(&text, boxes).ok()
}

/// The block entity a block in this state has, for those whose look the block's own model lacks:
/// what an app draws by itself (Plan.md P18.15).
///
/// azalea keeps no block entity of a world, but which blocks have one is known from their state,
/// so nothing has to be kept for a bot nobody watches.
pub(super) fn block_entity(state: BlockState) -> Option<BlockEntityKind> {
    let id = state.to_trait().id();
    let of_family = [
        ("_hanging_sign", BlockEntityKind::HangingSign),
        ("_sign", BlockEntityKind::Sign),
        ("_banner", BlockEntityKind::Banner),
        ("_skull", BlockEntityKind::Skull),
        ("_head", BlockEntityKind::Skull),
        ("shulker_box", BlockEntityKind::ShulkerBox),
        ("copper_chest", BlockEntityKind::Chest),
        ("copper_golem_statue", BlockEntityKind::CopperGolemStatue),
        ("_shelf", BlockEntityKind::Shelf),
        ("campfire", BlockEntityKind::Campfire),
    ];
    match state.as_block_kind() {
        BlockKind::Chest => Some(BlockEntityKind::Chest),
        BlockKind::TrappedChest => Some(BlockEntityKind::TrappedChest),
        BlockKind::EnderChest => Some(BlockEntityKind::EnderChest),
        BlockKind::DecoratedPot => Some(BlockEntityKind::DecoratedPot),
        BlockKind::Conduit => Some(BlockEntityKind::Conduit),
        BlockKind::Bell => Some(BlockEntityKind::Bell),
        BlockKind::EnchantingTable => Some(BlockEntityKind::EnchantingTable),
        BlockKind::Lectern => Some(BlockEntityKind::Lectern),
        BlockKind::PistonHead => None,
        _ => of_family
            .into_iter()
            .find(|(family, _)| id.ends_with(family))
            .map(|(_, kind)| kind),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use rstest::rstest;

    use super::*;

    fn every_state() -> impl Iterator<Item = BlockState> {
        (0..=u32::from(BlockState::MAX_ID)).map(|id| BlockState::try_from(id).unwrap())
    }

    /// The states a name without its namespace stands for: all of a block's, or one.
    fn called(name: &str) -> Vec<BlockState> {
        let states: Vec<BlockState> = every_state()
            .filter(|state| {
                let whole = super::name(*state).unwrap();
                let text = whole.as_str().trim_start_matches("minecraft:");
                text == name || text.split('[').next() == Some(name)
            })
            .collect();
        assert!(!states.is_empty(), "no state is called {name}");
        states
    }

    #[test]
    fn every_state_has_a_name_of_its_own() {
        let names: BTreeSet<String> = every_state()
            .map(|state| name(state).unwrap().as_str().to_owned())
            .collect();

        assert_eq!(names.len(), usize::from(BlockState::MAX_ID) + 1);
        assert!(names.contains("minecraft:stone"));
        assert!(names.contains("minecraft:oak_log[axis=y]"));
        assert!(names.contains("minecraft:ladder[facing=east,waterlogged=true]"));
    }

    /// The outline is the block's own, in the parts it travels in.
    #[test]
    fn a_name_carries_the_outline() {
        let carpet = name(BlockKind::WhiteCarpet.into()).unwrap();
        let low = OutlineBox::between([0.0; 3], [1.0, 0.0625, 1.0]).unwrap();

        assert_eq!(carpet.outline(), [low]);
        assert_eq!(name(BlockKind::Water.into()).unwrap().outline(), []);
    }

    #[rstest]
    // Full cubes one sees through.
    #[case("glass", true, true)]
    #[case("red_stained_glass", true, true)]
    #[case("oak_leaves", true, true)]
    #[case("copper_grate", true, true)]
    #[case("ice", true, true)]
    #[case("spawner", true, true)]
    #[case("mangrove_roots", true, true)]
    #[case("water", true, true)]
    #[case("bubble_column", true, true)]
    // What one sees past from above, and what covers its place.
    #[case("ladder", true, true)]
    #[case(
        "oak_fence[east=false,north=false,south=false,waterlogged=false,west=false]",
        true,
        true
    )]
    #[case("torch", true, true)]
    #[case("dandelion", true, true)]
    #[case(
        "glass_pane[east=true,north=true,south=true,waterlogged=false,west=true]",
        true,
        true
    )]
    #[case("oak_slab[type=bottom,waterlogged=false]", true, false)]
    #[case("oak_stairs", true, false)]
    #[case("white_carpet", true, false)]
    #[case(
        "oak_trapdoor[facing=north,half=top,open=false,powered=false,waterlogged=false]",
        true,
        false
    )]
    #[case("chest", true, false)]
    #[case("snow[layers=1]", true, false)]
    // A closed door too: it's a thin wall, and a bot may stand in it.
    #[case("oak_door", true, true)]
    // Nobody sees these at all, and the app draws them as nothing.
    #[case("barrier", true, true)]
    #[case("structure_void", true, true)]
    #[case("light", true, true)]
    #[case("moving_piston", true, true)]
    // Full cubes.
    #[case("stone", false, false)]
    #[case("diamond_ore", false, false)]
    #[case("oak_slab[type=double,waterlogged=false]", false, false)]
    #[case("packed_ice", false, false)]
    #[case("blue_ice", false, false)]
    #[case("redstone_block", false, false)]
    #[case("glowstone", false, false)]
    #[case("trial_spawner", false, false)]
    // Solid to a server though they don't fill their cube, or look as if.
    #[case("soul_sand", false, false)]
    #[case("mud", false, false)]
    #[case("red_shulker_box", false, false)]
    #[case("shulker_box", false, false)]
    // What one sees nothing through, or only a slit above.
    #[case("lava", false, false)]
    #[case("farmland", false, false)]
    #[case("dirt_path", false, false)]
    // Nothing one bumps into, and still one sees nothing through it.
    #[case("powder_snow", false, false)]
    #[case("snow[layers=8]", false, false)]
    fn a_state_is_open_to_the_side_and_from_above(
        #[case] of: &str,
        #[case] open: bool,
        #[case] sky: bool,
    ) {
        for state in called(of) {
            let is_open = is_open(state);
            let answers = (is_open, is_open && lets_sky_through(state));
            assert_eq!(answers, (open, sky), "{:?}", name(state));
        }
    }

    #[rstest]
    #[case::rock_to_air("stone", "air", true)]
    #[case::rock_to_glass("stone", "glass", true)]
    #[case::rock_to_a_moving_block("stone", "moving_piston", true)]
    #[case::glass_to_air("glass", "air", true)]
    #[case::still_lava("lava[level=0]", "air", true)]
    #[case::rock_to_rock("stone", "dirt", false)]
    #[case::a_flower_to_air("dandelion", "air", false)]
    #[case::air_to_rock("air", "stone", false)]
    #[case::a_field_to_air("farmland[moisture=0]", "air", false)]
    fn a_block_opens_where_it_may_have_hidden_something(
        #[case] old: &str,
        #[case] new: &str,
        #[case] is_opening: bool,
    ) {
        assert_eq!(opens(called(old)[0], called(new)[0]), is_opening);
    }

    /// What's open is never what a server may hide something behind, but for what one sees
    /// through anyway.
    #[test]
    fn nothing_open_may_hide_anything_but_the_listed() {
        let both: BTreeSet<&str> = every_state()
            .filter(|state| is_open(*state) && may_hide(*state))
            .map(|state| state.to_trait().id())
            .collect();

        for id in &both {
            assert!(is_see_through(called(id)[0].as_block_kind()), "{id}");
        }
        assert!(both.contains("glass") && !both.contains("stone"));
    }

    /// What `harness solid` wrote on a Paper server of this version: its version, how many states
    /// it has, which of them its anti-xray calls solid, and the blocks with a block entity. The
    /// slow tests hold it against the server, and say how it's made anew (`view.rs`).
    const PAPERS: &str = include_str!("paper.txt");

    /// The rest of the line of Paper's table that begins with `name`.
    fn papers(name: &str) -> &'static str {
        let mut lines = PAPERS.lines().filter_map(|line| line.split_once(' '));
        let found = lines.find(|(first, _)| *first == name);
        found
            .unwrap_or_else(|| panic!("Paper's table has no {name}"))
            .1
    }

    /// A new version of Minecraft needs Paper's table anew, and a look at its new blocks.
    #[test]
    fn papers_table_is_of_this_version() {
        assert_eq!(papers("version"), azalea::protocol::packets::VERSION_NAME);
        assert_eq!(papers("states"), every_state().count().to_string());
    }

    /// Behind what Paper calls solid may be fakes: none of it is open, and where it goes, what's
    /// behind it waits for the server's word.
    #[test]
    fn nothing_solid_to_paper_is_open() {
        let mut solid = 0;
        for range in papers("solid").split(' ') {
            let (first, last) = range.split_once('-').unwrap();
            for id in first.parse::<u32>().unwrap()..=last.parse().unwrap() {
                let state = BlockState::try_from(id).unwrap();
                assert!(may_hide(state) && !is_open(state), "{:?}", name(state));
                solid += 1;
            }
        }
        assert!(solid > 1000, "{solid}");
    }

    #[test]
    fn what_has_a_block_entity_here_has_one_in_paper() {
        let papers: BTreeSet<&str> = papers("block-entities").split(' ').collect();
        let ours = every_state().filter(|state| block_entity(*state).is_some());
        let ours: BTreeSet<&str> = ours.map(|state| state.to_trait().id()).collect();

        assert_eq!(
            ours.difference(&papers).collect::<Vec<_>>(),
            Vec::<&&str>::new()
        );
    }

    #[rstest]
    #[case("chest", BlockEntityKind::Chest)]
    #[case("waxed_oxidized_copper_chest", BlockEntityKind::Chest)]
    #[case("oak_wall_hanging_sign", BlockEntityKind::HangingSign)]
    #[case("oak_hanging_sign", BlockEntityKind::HangingSign)]
    #[case("oak_wall_sign", BlockEntityKind::Sign)]
    #[case("red_wall_banner", BlockEntityKind::Banner)]
    #[case("player_head", BlockEntityKind::Skull)]
    #[case("skeleton_wall_skull", BlockEntityKind::Skull)]
    #[case("red_shulker_box", BlockEntityKind::ShulkerBox)]
    #[case("soul_campfire", BlockEntityKind::Campfire)]
    fn a_block_with_a_look_of_its_own_has_a_block_entity(
        #[case] of: &str,
        #[case] kind: BlockEntityKind,
    ) {
        assert_eq!(block_entity(called(of)[0]), Some(kind));
    }

    #[rstest]
    #[case("piston_head")]
    #[case("bookshelf")]
    #[case("stone")]
    #[case("red_bed")]
    fn another_has_none(#[case] of: &str) {
        assert_eq!(block_entity(called(of)[0]), None);
    }
}
