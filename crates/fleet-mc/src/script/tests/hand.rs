//! What a script does with the item in the bot's hand, right behind a
//! selection (Plan.md P18.28): the server does everything with the slot it has
//! selected itself.

use azalea::client_inventory::ensure_has_sent_carried_item;
use azalea::entity::metadata::Health;
use azalea::protocol::packets::game::{
    ClientboundContainerSetContent, ClientboundGamePacket, ClientboundSetHeldSlot,
    ServerboundPlayerLoaded, ServerboundSetCarriedItem,
};

use super::*;
use crate::testing::sent;

/// The first hotbar slot in window 0.
const FIRST: usize = 36;

fn bread(count: i32) -> ItemStack {
    ItemStack::new(ItemKind::Bread, count)
}

impl Scene {
    /// A bot on a server that placed it, told it its inventory, with `stack`
    /// in the first hotbar slot, which is selected, and heard that its client
    /// has loaded.
    fn joined_with(stack: ItemStack) -> Self {
        let mut scene = Self::placed();
        let bot = scene.bot;
        scene
            .app
            .add_systems(GameTick, ensure_has_sent_carried_item);
        let world = scene.app.world_mut();
        world.entity_mut(bot).insert((InGameState, Health(20.0)));
        world.trigger(SendGamePacketEvent::new(bot, ServerboundPlayerLoaded));
        scene.receives(ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot {
            slot: 0,
        }));
        let mut items = vec![ItemStack::Empty; 46];
        items[FIRST] = stack;
        scene.receives(ClientboundGamePacket::ContainerSetContent(
            ClientboundContainerSetContent {
                container_id: 0,
                state_id: 1,
                items,
                carried_item: ItemStack::Empty,
            },
        ));
        scene.tick();
        scene
    }

    /// The bot selects a hotbar slot, as azalea's own event does it.
    fn selects(&mut self, slot: u8) {
        let mut inventory = self.app.world_mut().get_mut::<Inventory>(self.bot).unwrap();
        inventory.selected_hotbar_slot = slot;
    }
}

// --- Right behind a selection ---

/// The release of the use button, as the server reads it.
fn release() -> Vec<u8> {
    sent(&ServerboundGamePacket::PlayerAction(
        actions::release_use_item_packet(),
    ))
}

fn attack_of_the_pig() -> Vec<u8> {
    let packet = ServerboundGamePacket::Attack(ServerboundAttack {
        entity_id: MinecraftEntityId(10),
    });
    actions::attack_packet(packet.id(), 10)
}

fn releases_the_button(world: &mut World, bot: Entity) -> Result<(), SessionError> {
    act(world, bot, GameAction::Release(RIGHT))
}

fn releases_all(world: &mut World, bot: Entity) -> Result<(), SessionError> {
    act(world, bot, GameAction::ReleaseAll)
}

/// azalea names a slot the bot selected only in its next game tick, and these
/// go out at once: the slot goes ahead of them, and not again behind them.
#[rstest]
#[case::the_attack(actions::attack, attack_of_the_pig())]
#[case::the_swap_key(actions::swap_hands, actions::swap_hands_packet())]
#[case::a_scripts_release_of_the_use(releases_the_button, release())]
#[case::letting_go_of_everything(releases_all, release())]
#[case::a_step_modes_release_of_the_use(actions::release_use, release())]
fn what_uses_the_hand_at_once_goes_behind_the_selected_slot(
    #[case] does: fn(&mut World, Entity) -> Result<(), SessionError>,
    #[case] packet: Vec<u8>,
) {
    let mut scene = Scene::joined_with(bread(5));
    let mut wire = scene.wired();
    scene.a_pig_under_the_crosshair(10);

    scene.selects(4);
    let bot = scene.bot;
    assert_eq!(does(scene.app.world_mut(), bot), Ok(()));
    scene.tick();

    let named = sent(&ServerboundGamePacket::SetCarriedItem(
        ServerboundSetCarriedItem { slot: 4 },
    ));
    assert_eq!(scene.written(&mut wire), [named, packet]);
}

/// Outside the game state azalea is handed no slot to name, which it would
/// log as an error: the bot names it once it's in the game.
#[test]
fn a_slot_is_named_only_in_the_game() {
    let mut scene = Scene::joined_with(bread(5));
    scene.a_pig_under_the_crosshair(10);
    let bot = scene.bot;
    scene
        .app
        .world_mut()
        .entity_mut(bot)
        .remove::<InGameState>();
    scene.selects(4);
    let handed_over = scene.sent.lock().unwrap().len();

    let attacked = actions::attack(scene.app.world_mut(), bot);

    assert_eq!(attacked, Err(SessionError::NotInWorld));
    assert_eq!(scene.sent.lock().unwrap().len(), handed_over);
    let mut wire = scene.wired();
    scene.tick();
    let named = sent(&ServerboundGamePacket::SetCarriedItem(
        ServerboundSetCarriedItem { slot: 4 },
    ));
    assert_eq!(scene.written(&mut wire), [named]);
}
