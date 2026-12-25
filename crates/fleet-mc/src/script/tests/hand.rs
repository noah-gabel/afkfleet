//! What a script does with the item in the bot's hand, right behind a
//! selection and right behind a drop (Plan.md P18.28, P18.30): the server does
//! everything with the slot it has selected itself, and a drop is no use.

use azalea::client_inventory::ensure_has_sent_carried_item;
use azalea::entity::metadata::Health;
use azalea::protocol::packets::game::{
    ClientboundContainerSetContent, ClientboundContainerSetSlot, ClientboundGamePacket,
    ClientboundSetHeldSlot, ServerboundPlayerLoaded, ServerboundSetCarriedItem,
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

    /// The server tells what the first hotbar slot holds.
    fn tells(&mut self, stack: ItemStack) {
        self.receives(ClientboundGamePacket::ContainerSetSlot(
            ClientboundContainerSetSlot {
                container_id: 0,
                state_id: 2,
                slot: FIRST.try_into().unwrap(),
                item_stack: stack,
            },
        ));
    }

    /// How many the bot's own copy has in its hand.
    fn in_hand(&self) -> i32 {
        self.get::<Inventory>().unwrap().held_item().count()
    }

    /// The bot holds the right button until the bread in its hand is used up,
    /// and has eaten at it for ten ticks.
    fn eats(&mut self) {
        assert_eq!(self.act(GameAction::HoldUntilUsed), Ok(()));
        assert_eq!(uses_over(self, 10), [0]);
    }

    /// Whether the right button is down still, and what the session said it
    /// let go of since the last call.
    fn holds_on(&mut self) -> (bool, Vec<SessionEvent>) {
        (self.held().right.is_some(), self.events())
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

// --- A drop from what the bot is using ---

/// The bot drops one of the bread it eats: the meal goes on, on the server
/// too, and ends when a piece is eaten.
#[test]
fn a_drop_from_the_stack_in_use_is_no_use_of_it() {
    let mut scene = Scene::joined_with(bread(5));
    scene.eats();

    scene.tap(key(Key::Drop));
    let left = scene.in_hand();
    let used = uses_over(&mut scene, 20);
    let eating = scene.holds_on();
    scene.tells(bread(3));
    scene.tick();
    let eaten = scene.holds_on();

    assert_eq!(left, 4);
    assert_eq!(used, Vec::<usize>::new());
    assert_eq!(eating, (true, vec![]));
    assert_eq!(eaten, (false, vec![SessionEvent::LetGo(LetGo::ItemUsed)]));
    let action = |action| Sent::Action(action, BlockPos::default());
    assert_eq!(
        scene.actions_sent(),
        [
            action(PlayerAction::DropItem),
            action(PlayerAction::ReleaseUseItem)
        ]
    );
}

/// Nothing is left to use up: the hold ends, as when the item is gone in any
/// other way.
#[rstest]
#[case::the_last_one(1, Key::Drop)]
#[case::the_whole_stack(5, Key::DropStack)]
fn a_drop_that_empties_the_hand_ends_a_hold_until_used(#[case] count: i32, #[case] drops: Key) {
    let mut scene = Scene::joined_with(bread(count));
    scene.eats();

    scene.tap(key(drops));
    scene.tick();

    assert_eq!(scene.in_hand(), 0);
    let ended = (false, vec![SessionEvent::LetGo(LetGo::ItemUsed)]);
    assert_eq!(scene.holds_on(), ended);
}

/// A plugin on the server may cancel a drop, and the server then tells the
/// stack as it was: nothing was used up then either. A piece that's eaten
/// after it was.
#[rstest]
#[case::the_only_drop(1, 5)]
#[case::both_drops(2, 5)]
#[case::the_second_of_two(2, 4)]
fn a_drop_the_server_refused_is_no_use_either(#[case] drops: usize, #[case] told: i32) {
    let mut scene = Scene::joined_with(bread(5));
    scene.eats();
    for _ in 0..drops {
        scene.tap(key(Key::Drop));
        scene.tick();
    }

    scene.tells(bread(told));
    scene.tick();
    let refused = scene.holds_on();
    scene.tells(bread(told - 1));
    scene.tick();
    let eaten = scene.holds_on();

    assert_eq!(refused, (true, vec![]));
    assert_eq!(eaten, (false, vec![SessionEvent::LetGo(LetGo::ItemUsed)]));
}

/// The server told that a piece was eaten, and before the game tick that
/// would see it the bot drops one: the hold ends all the same.
#[test]
fn a_use_the_bot_has_not_seen_yet_counts_behind_a_drop() {
    let mut scene = Scene::joined_with(bread(5));
    scene.eats();

    scene.tells(bread(4));
    scene.tap(key(Key::Drop));
    scene.tick();

    assert_eq!(scene.in_hand(), 3);
    let ended = (false, vec![SessionEvent::LetGo(LetGo::ItemUsed)]);
    assert_eq!(scene.holds_on(), ended);
}

/// More of the item than the bot dropped came into the hand: that's another
/// stack, as before.
#[test]
fn a_stack_that_grew_by_more_than_was_dropped_ends_a_hold_until_used() {
    let mut scene = Scene::joined_with(bread(5));
    scene.eats();
    scene.tap(key(Key::Drop));
    scene.tick();

    scene.tells(bread(6));
    scene.tick();

    let ended = (false, vec![SessionEvent::LetGo(LetGo::ItemUsed)]);
    assert_eq!(scene.holds_on(), ended);
}
