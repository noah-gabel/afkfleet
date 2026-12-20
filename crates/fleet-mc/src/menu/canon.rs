//! An item's components in one canonical form: [`ItemData`] (ADR-0050,
//! B3; Plan.md P17.16).
//!
//! Each component is written through azalea's own codec, which names every
//! value by its identifier, so making the data needs no registry: an item's
//! data is the same in a slot and in a merchant's offer. azalea itself reads
//! every game packet with the world's registries once the bot has a world
//! (`read_packets`, in azalea-client's `plugins/connection.rs`), so a value
//! a registry names reaches fleet-mc as its identifier.
//!
//! The codec writes into [`Canon`], a tree in which every map is sorted, at
//! every level: an enchantment map, a block state's properties, a compound
//! of custom data, and the components of an item inside a shulker box or a
//! bundle. The tree is then written out once, each value with its kind and
//! its length, so two different trees never give the same bytes.
//!
//! A parent holds its children by reference, never by copy, and the tree is
//! written out in one pass. Only a map's sort costs more than its size: its
//! entries are compared, `k log k` times for `k` of them.
//!
//! **An item's size is a server's choice, so what its data costs has a
//! bound** (Plan.md P17.20). Before anything is written, [`measure`] counts
//! by reference what the codec will copy on the way, which a value nested in
//! texts or lists can make many times its size: at most [`ITEM_COPIES`]
//! bytes an item. Then every value the codec writes into the tree is charged
//! as it's made, at what its node takes: at most [`ITEM_BYTES`] an item,
//! which also bounds the bytes its [`ItemData`] keeps. A whole read (the
//! bot's inventory, the open screen and its cursor, a merchant's offers, or
//! one click's prediction) has a [`Budget`] of [`READ_COPIES`] and
//! [`READ_BYTES`] for all its items, and each item gets at most what's left
//! of it, so the read stays within it however many slots a server fills.
//!
//! An item past its limit, or past what's left of the read's, keeps no
//! encoding of its components: its data is bytes no other read gives, as a
//! component's is that the codec can't write. Its kind, count, name, lore
//! and the rest a script reads are read as ever. Two reads of it never
//! compare equal, so the click guard refuses a click on it (`slot_changed`),
//! and a prediction that compares it with another item isn't sure, so a
//! correction of it reads `unclear` (ADR-0052).

mod measure;

use core::cell::Cell;
use core::mem::{size_of, size_of_val};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use azalea::codec::error::{ReadError, ReadResult, WriteError, WriteResult};
use azalea::codec::number::Number;
use azalea::codec::{Codec, Ops};
use azalea::registry::item::components::patch::DataComponentPatch;
use fleet_core::script::menu::ItemData;

/// The most the codec may copy while it writes one item, as [`measure`]
/// counts it. The deepest item azalea accepts (127 containers, the
/// innermost item named by a text 255 hover events deep) copies 18.6 MB;
/// vanilla's heavy items far less: a written book of 100 full pages
/// 0.4 MB, a shulker box of 27 of them 10.6 MB.
pub(super) const ITEM_COPIES: usize = 32 << 20;

/// The most one item's tree may take, and so the most bytes its
/// [`ItemData`] has. A written book of 100 full pages takes 0.12 MB, a
/// shulker box of 27 enchanted tools 0.05 MB, one of 27 full bundles
/// 0.33 MB; a shulker box of 27 full written books (3.3 MB) is past it.
pub(super) const ITEM_BYTES: usize = 512 << 10;

/// The most the codec may copy for all the items of one read: as much as
/// one item may.
pub(super) const READ_COPIES: usize = 32 << 20;

/// The most the trees of all the items of one read may take, and so the
/// most bytes their data keeps together: room for a screen and the bot's
/// slots all holding shulker boxes of enchanted tools (91 of them, 4.4 MB).
pub(super) const READ_BYTES: usize = 8 << 20;

/// What one read may still spend on its items' data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Budget {
    copies: usize,
    bytes: usize,
}

impl Budget {
    /// A whole read's: [`READ_COPIES`] and [`READ_BYTES`].
    pub(super) const fn read() -> Self {
        Self {
            copies: READ_COPIES,
            bytes: READ_BYTES,
        }
    }
}

/// An item's data as [`data_within`] made it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Made {
    /// The data.
    pub(super) data: ItemData,
    /// Whether it's the components' own encoding, which equals another
    /// item's exactly when their components are equal. `false` when it, or
    /// a component in it, is bytes no other read gives.
    pub(super) exact: bool,
}

/// Every data component of an item, in one encoding whatever order they
/// came in at any level: each by its kind's identifier (a removed one with
/// a `!` before it), sorted, then its value. Within the item's limits and
/// what's left of `budget`, which pays for it; past them, bytes no other
/// read gives (see the module's docs).
pub(super) fn data_within(patch: &DataComponentPatch, budget: &mut Budget) -> Made {
    #[cfg(test)]
    MADE.with(|made| made.set(made.get() + 1));
    if patch.is_empty() {
        return Made {
            data: ItemData::default(),
            exact: true,
        };
    }
    let copies = measure::copies(patch, ITEM_COPIES.min(budget.copies));
    let spent = copies.unwrap_or_else(|spent| spent);
    budget.copies = budget.copies.saturating_sub(spent);
    if copies.is_err() {
        return unique();
    }
    let (written, used) = metered(ITEM_BYTES.min(budget.bytes), || encoded(patch));
    budget.bytes = budget.bytes.saturating_sub(used);
    written.unwrap_or_else(unique)
}

/// [`data_within`] with a whole read's budget.
#[cfg(test)]
pub(super) fn data(patch: &DataComponentPatch) -> ItemData {
    data_within(patch, &mut Budget::read()).data
}

#[cfg(test)]
thread_local! {
    /// How many times [`data_within`] ran on this thread.
    static MADE: Cell<usize> = const { Cell::new(0) };
}

/// How many times [`data_within`] has run on this thread.
#[cfg(test)]
pub(super) fn made() -> usize {
    MADE.with(Cell::get)
}

/// The encoding itself; `None` when the meter stopped it.
fn encoded(patch: &DataComponentPatch) -> Option<Made> {
    let mut exact = true;
    let mut entries = Vec::new();
    for (kind, component) in patch.iter() {
        let entry = match component {
            Some(component) => {
                let value = value(component.codec_write_value::<Canon>());
                exact &= !matches!(*value.0, Node::Unique(_));
                (Canon::create_string(kind.to_str()).ok()?, value)
            }
            None => (
                Canon::create_string(&format!("!{}", kind.to_str())).ok()?,
                Canon::empty_map().ok()?,
            ),
        };
        entries.push(entry);
    }
    if over() {
        return None;
    }
    entries.sort_unstable();
    let mut bytes = Vec::new();
    for (kind, component) in &entries {
        kind.write(&mut bytes);
        component.write(&mut bytes);
    }
    Some(Made {
        data: ItemData::new(bytes),
        exact,
    })
}

/// A component's value as written, or, when the codec couldn't write it,
/// one no other call gives.
fn value(written: WriteResult<Canon>) -> Canon {
    written.unwrap_or_else(|_| Canon::node(Node::Unique(next())))
}

/// Data no other call gives: for an item past its limits.
fn unique() -> Made {
    let mut bytes = Vec::new();
    Canon::node(Node::Unique(next())).write(&mut bytes);
    Made {
        data: ItemData::new(bytes),
        exact: false,
    }
}

/// A number no other call gets.
fn next() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// What the item being written may still take of the tree, on this thread;
/// `None` while no item is being written.
#[derive(Debug, Clone, Copy)]
struct Meter {
    left: usize,
    over: bool,
}

thread_local! {
    static METER: Cell<Option<Meter>> = const { Cell::new(None) };
}

/// Runs `write` with a meter of `limit` bytes: what it wrote, and what it
/// took of the meter.
fn metered<T>(limit: usize, write: impl FnOnce() -> T) -> (T, usize) {
    /// Takes the meter away however `write` ends.
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            METER.with(|meter| meter.set(None));
        }
    }
    METER.with(|meter| {
        meter.set(Some(Meter {
            left: limit,
            over: false,
        }));
    });
    let off = Off;
    let written = write();
    let left = METER.with(Cell::get).map_or(0, |meter| meter.left);
    drop(off);
    (written, limit.saturating_sub(left))
}

/// Charges `bytes` to the item being written: an error once it's past its
/// limit, and every time after.
fn charge(bytes: usize) -> WriteResult<()> {
    METER.with(|meter| {
        let Some(now) = meter.get() else {
            return Ok(());
        };
        match now.left.checked_sub(bytes) {
            Some(left) if !now.over => {
                meter.set(Some(Meter { left, over: false }));
                Ok(())
            }
            _ => {
                meter.set(Some(Meter {
                    left: now.left,
                    over: true,
                }));
                Err(WriteError::custom("past the item's limit"))
            }
        }
    })
}

/// Whether the item being written went past its limit.
fn over() -> bool {
    METER.with(Cell::get).is_some_and(|meter| meter.over)
}

/// What a value of the tree takes beside its own bytes: its node, shared,
/// and its place in its parent.
const NODE: usize = size_of::<Node>() + 2 * size_of::<usize>() + size_of::<Canon>();

/// A value as azalea's codec writes it, with every map sorted.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Canon(Arc<Node>);

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    /// A number: its kind (the order of [`Number`]'s variants) and its
    /// bits.
    Number(u8, u64),
    Boolean(bool),
    Text(Box<str>),
    Bytes(Box<[u8]>),
    Ints(Box<[i32]>),
    Longs(Box<[i64]>),
    List(Box<[Canon]>),
    /// Sorted by key, then by value.
    Map(Box<[(Canon, Canon)]>),
    /// A component the codec couldn't write: equal to nothing else.
    Unique(u64),
}

impl Canon {
    fn node(node: Node) -> Self {
        Self(Arc::new(node))
    }

    fn text(text: &str) -> Self {
        Self::node(Node::Text(text.into()))
    }

    /// Writes the value out: its kind, then a length or a count where it
    /// has one, then its parts.
    fn write(&self, bytes: &mut Vec<u8>) {
        match &*self.0 {
            Node::Number(kind, bits) => {
                bytes.push(0);
                bytes.push(*kind);
                bytes.extend_from_slice(&bits.to_le_bytes());
            }
            Node::Boolean(value) => bytes.extend_from_slice(&[1, u8::from(*value)]),
            Node::Text(text) => {
                bytes.push(2);
                length(bytes, text.len());
                bytes.extend_from_slice(text.as_bytes());
            }
            Node::Bytes(values) => {
                bytes.push(3);
                length(bytes, values.len());
                bytes.extend_from_slice(values);
            }
            Node::Ints(values) => {
                bytes.push(4);
                length(bytes, values.len());
                for value in values {
                    bytes.extend_from_slice(&value.to_le_bytes());
                }
            }
            Node::Longs(values) => {
                bytes.push(5);
                length(bytes, values.len());
                for value in values {
                    bytes.extend_from_slice(&value.to_le_bytes());
                }
            }
            Node::List(values) => {
                bytes.push(6);
                length(bytes, values.len());
                for value in values {
                    value.write(bytes);
                }
            }
            Node::Map(entries) => {
                bytes.push(7);
                length(bytes, entries.len());
                for (key, value) in entries {
                    key.write(bytes);
                    value.write(bytes);
                }
            }
            Node::Unique(number) => {
                bytes.push(0xff);
                bytes.extend_from_slice(&number.to_le_bytes());
            }
        }
    }
}

/// A length or a count, in eight bytes: never cut short.
fn length(bytes: &mut Vec<u8>, length: usize) {
    bytes.extend_from_slice(&u64::try_from(length).unwrap_or(u64::MAX).to_le_bytes());
}

/// A number's kind and its bits, the same for the same number.
fn number(number: Number) -> Node {
    let (kind, bits) = match number {
        Number::Byte(value) => (0, i64::from(value).to_le_bytes()),
        Number::Short(value) => (1, i64::from(value).to_le_bytes()),
        Number::Int(value) => (2, i64::from(value).to_le_bytes()),
        Number::Long(value) => (3, value.to_le_bytes()),
        Number::Float(value) => (4, u64::from(value.to_bits()).to_le_bytes()),
        Number::Double(value) => (5, value.to_bits().to_le_bytes()),
    };
    Node::Number(kind, u64::from_le_bytes(bits))
}

/// Only ever written into, never read back or written itself.
impl Codec for Canon {
    type Incomplete = ReadResult<Self>;

    fn codec_read<O: Ops>(_: &O) -> ReadResult<Self> {
        Err(ReadError::unimplemented())
    }

    fn codec_write<O: Ops>(&self) -> WriteResult<O> {
        Err(WriteError::unimplemented())
    }
}

/// Every constructor azalea's codec writes with, each charged to the meter
/// before it makes its node, and failing only past the item's limit; the
/// readers are the trait's own, which refuse.
impl Ops for Canon {
    type List = Vec<Self>;
    type Map = Vec<(Self, Self)>;

    fn create_number(n: Number) -> WriteResult<Self> {
        charge(NODE)?;
        Ok(Self::node(number(n)))
    }

    fn create_boolean(v: bool) -> WriteResult<Self> {
        charge(NODE)?;
        Ok(Self::node(Node::Boolean(v)))
    }

    fn create_list(list: &[Self]) -> WriteResult<Self> {
        charge(NODE.saturating_add(size_of_val(list)))?;
        Ok(Self::node(Node::List(list.into())))
    }

    fn create_map(map: &[(Self, Self)]) -> WriteResult<Self> {
        charge(NODE.saturating_add(size_of_val(map)))?;
        let mut entries: Box<[(Self, Self)]> = map.into();
        entries.sort_unstable();
        Ok(Self::node(Node::Map(entries)))
    }

    fn create_string(v: &str) -> WriteResult<Self> {
        charge(NODE.saturating_add(v.len()))?;
        Ok(Self::text(v))
    }

    fn create_byte_list(v: &[u8]) -> WriteResult<Self> {
        charge(NODE.saturating_add(v.len()))?;
        Ok(Self::node(Node::Bytes(v.into())))
    }

    fn create_int_list(v: &[i32]) -> WriteResult<Self> {
        charge(NODE.saturating_add(size_of_val(v)))?;
        Ok(Self::node(Node::Ints(v.into())))
    }

    fn create_long_list(v: &[i64]) -> WriteResult<Self> {
        charge(NODE.saturating_add(size_of_val(v)))?;
        Ok(Self::node(Node::Longs(v.into())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(value: &Canon) -> Vec<u8> {
        let mut bytes = Vec::new();
        value.write(&mut bytes);
        bytes
    }

    fn text(text: &str) -> Canon {
        Canon::create_string(text).unwrap()
    }

    fn int(value: i32) -> Canon {
        Canon::create_number(Number::Int(value)).unwrap()
    }

    #[test]
    fn a_maps_entries_in_any_order_are_written_the_same() {
        let one = Canon::create_map(&[(text("b"), int(2)), (text("a"), int(1))]).unwrap();
        let other = Canon::create_map(&[(text("a"), int(1)), (text("b"), int(2))]).unwrap();

        assert_eq!(written(&one), written(&other));
    }

    #[test]
    fn a_lists_order_is_kept() {
        let one = Canon::create_list(&[int(1), int(2)]).unwrap();
        let other = Canon::create_list(&[int(2), int(1)]).unwrap();

        assert_ne!(written(&one), written(&other));
    }

    /// Each value carries its kind and its length, so no two different
    /// values are written the same.
    #[test]
    fn different_values_are_never_written_the_same() {
        let values = [
            text("ab"),
            Canon::create_list(&[text("a"), text("b")]).unwrap(),
            Canon::create_list(&[text("ab")]).unwrap(),
            Canon::create_map(&[(text("a"), text("b"))]).unwrap(),
            Canon::create_byte_list(b"ab").unwrap(),
            Canon::create_number(Number::Byte(1)).unwrap(),
            Canon::create_number(Number::Int(1)).unwrap(),
            Canon::create_number(Number::Float(1.0)).unwrap(),
            Canon::create_number(Number::Double(1.0)).unwrap(),
            Canon::create_boolean(true).unwrap(),
            Canon::create_int_list(&[1]).unwrap(),
            Canon::create_long_list(&[1]).unwrap(),
            Canon::empty_map().unwrap(),
            Canon::empty_list().unwrap(),
        ];
        let written: Vec<_> = values.iter().map(written).collect();

        for (index, one) in written.iter().enumerate() {
            for other in written.iter().skip(index + 1) {
                assert_ne!(one, other);
            }
        }
    }

    #[test]
    fn a_value_the_codec_couldnt_write_is_equal_to_nothing() {
        let one = value(Err(WriteError::unimplemented()));
        let other = value(Err(WriteError::unimplemented()));

        assert_ne!(written(&one), written(&other));
        assert_ne!(one, other);
    }

    #[test]
    fn canon_is_never_read_or_written_itself() {
        let canon = text("a");

        assert!(Canon::codec_read(&canon).is_err());
        assert!(canon.codec_write::<Canon>().is_err());
    }

    // --- The deepest item, on a host thread (P17.10) ---

    use std::io;

    use azalea::buf::{AzBuf as _, AzBufVar as _, Ctx};
    use azalea::protocol::packets::ProtocolPacket as _;
    use azalea::protocol::packets::game::{ClientboundContainerSetSlot, ClientboundGamePacket};
    use azalea::protocol::read::deserialize_packet;
    use azalea::registry::builtin::{DataComponentKind, ItemKind};
    use azalea::registry::item::ItemStack;

    use crate::testing::{Nesting, on_a_host_thread, text_chain};

    /// The start of a patch of one component with data and none removed:
    /// `kind`, whose value comes next.
    fn one_component(bytes: &mut Vec<u8>, kind: DataComponentKind) {
        let ctx = Ctx::default();
        1_u32.azalea_write_var(ctx, bytes).unwrap();
        0_u32.azalea_write_var(ctx, bytes).unwrap();
        kind.azalea_write(ctx, bytes).unwrap();
    }

    /// A slot packet's bytes as a connection reads them, its ID first: a
    /// shulker box whose container holds one item, which holds one in its
    /// own container, `containers` containers deep. The innermost item is
    /// a stone named by the deepest text azalea accepts, 255 texts each in
    /// the one before's hover event. Written byte by byte as a server sends
    /// it.
    fn nested_containers(containers: usize) -> Vec<u8> {
        let ctx = Ctx::default();
        let packet = ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
            container_id: 0,
            state_id: 0,
            slot: 0,
            item_stack: ItemStack::Empty,
        });
        let mut bytes = Vec::new();
        packet.id().azalea_write_var(ctx, &mut bytes).unwrap();
        // The window, its state and the slot.
        1_i32.azalea_write_var(ctx, &mut bytes).unwrap();
        1_u32.azalea_write_var(ctx, &mut bytes).unwrap();
        0_u16.azalea_write(ctx, &mut bytes).unwrap();
        // The item: its count, then its kind.
        1_i32.azalea_write_var(ctx, &mut bytes).unwrap();
        ItemKind::ShulkerBox.azalea_write(ctx, &mut bytes).unwrap();
        for level in 1..=containers {
            // A container of one item that is there: its kind, its count.
            one_component(&mut bytes, DataComponentKind::Container);
            1_u32.azalea_write_var(ctx, &mut bytes).unwrap();
            true.azalea_write(ctx, &mut bytes).unwrap();
            let kind = if level == containers {
                ItemKind::Stone
            } else {
                ItemKind::ShulkerBox
            };
            kind.azalea_write(ctx, &mut bytes).unwrap();
            1_i32.azalea_write_var(ctx, &mut bytes).unwrap();
        }
        one_component(&mut bytes, DataComponentKind::CustomName);
        bytes.extend(text_chain(Nesting::HoverEvent, 255));
        bytes
    }

    /// A slot packet's `bytes` read twice as azalea's connection reads
    /// them, and the item's data made from each read, on a host thread
    /// within a bounded wait: the item's kind and both data, or why azalea
    /// refused it.
    fn read_on_a_host_thread(bytes: Vec<u8>) -> Result<(ItemKind, ItemData, ItemData), String> {
        on_a_host_thread(move || {
            let read = || match deserialize_packet::<ClientboundGamePacket>(
                Ctx::default(),
                &mut io::Cursor::new(bytes.as_slice()),
            ) {
                Ok(ClientboundGamePacket::ContainerSetSlot(slot)) => {
                    let item = slot.item_stack.as_present().expect("an item");
                    Ok((item.kind, data(&item.component_patch)))
                }
                Ok(other) => panic!("expected a slot, got {other:?}"),
                Err(error) => Err(error.to_string()),
            };
            let (kind, first) = read()?;
            let (_, second) = read()?;
            Ok((kind, first, second))
        })
    }

    /// The deepest item azalea accepts: 127 containers, each the only item
    /// of the one before's, the innermost item named by the deepest text.
    /// It's read, and its data made, on a host thread within a bounded
    /// wait, the same for the same bytes.
    #[test]
    fn the_deepest_item_azalea_accepts_is_read_and_its_data_made_on_a_host_thread() {
        let bytes = nested_containers(127);

        let (kind, first, second) = read_on_a_host_thread(bytes).unwrap();

        assert_eq!(kind, ItemKind::ShulkerBox);
        assert!(!first.is_empty());
        assert_eq!(first, second, "the same bytes made other data");
    }

    /// One container deeper, azalea's reader refuses the item: the packet
    /// is dropped whole, on a host thread, within a bounded wait.
    #[test]
    fn an_item_one_container_deeper_than_azalea_accepts_is_refused_on_a_host_thread() {
        let bytes = nested_containers(128);

        let read = read_on_a_host_thread(bytes);

        assert!(read.is_err(), "read: {read:?}");
    }

    // --- An item's bound (Plan.md P17.20) ---

    use azalea::protocol::simdnbt::Mutf8String;
    use azalea::protocol::simdnbt::owned::{NbtCompound, NbtList, NbtTag};
    use azalea::registry::item::components::{CustomData, DataComponent, IntangibleProjectile};

    /// A patch of one component, custom data whose key `a` holds `tag`.
    fn custom_data(tag: NbtTag) -> DataComponentPatch {
        let compound = NbtCompound::from_values(vec![(Mutf8String::from_string("a".into()), tag)]);
        let mut patch = DataComponentPatch::default();
        patch.insert_component(
            DataComponentKind::CustomData,
            Some(DataComponent::from(CustomData(compound))),
        );
        patch
    }

    /// The data of `patch` made twice, each time in a read of its own.
    fn made_twice(patch: &DataComponentPatch) -> (Made, Made) {
        (
            data_within(patch, &mut Budget::read()),
            data_within(patch, &mut Budget::read()),
        )
    }

    /// Past its limit, an item's data is bytes no other read gives, and no
    /// more of them than the limit, however much its components hold: here
    /// a list of a million numbers, a mebibyte on the wire.
    #[test]
    fn an_item_past_its_limit_gets_data_no_other_read_gives_within_the_bound() {
        let patch = custom_data(NbtTag::List(NbtList::Byte(vec![1; 1 << 20])));

        let (first, second) = made_twice(&patch);

        assert!(!first.exact);
        assert!(first.data.len() <= ITEM_BYTES, "{:?}", first.data);
        assert_ne!(first.data, second.data);
    }

    /// The bytes of custom data whose `a` is the text `payload`, written
    /// value by value, as ever.
    fn custom_text_as_ever(payload: &str) -> Vec<u8> {
        let mut bytes = Vec::new();
        Canon::text("minecraft:custom_data").write(&mut bytes);
        Canon::node(Node::Map(Box::new([(
            Canon::text("a"),
            Canon::text(payload),
        )])))
        .write(&mut bytes);
        bytes
    }

    /// Custom data whose text `a` makes the item's tree exactly its limit,
    /// with `more` bytes past it.
    fn custom_text_at_the_limit(more: usize) -> (DataComponentPatch, String) {
        let empty = custom_data(NbtTag::String(Mutf8String::from_string(String::new())));
        let (_, around) = metered(usize::MAX, || encoded(&empty));
        let payload = "x".repeat(ITEM_BYTES - around + more);
        let patch = custom_data(NbtTag::String(Mutf8String::from_string(payload.clone())));
        (patch, payload)
    }

    /// Just within its limit, an item's data is its components' own, as
    /// ever: the same bytes every read.
    #[test]
    fn an_item_just_within_its_limit_is_made_as_ever() {
        let (patch, payload) = custom_text_at_the_limit(0);

        let (first, second) = made_twice(&patch);

        assert!(first.exact);
        assert_eq!(first.data, ItemData::new(custom_text_as_ever(&payload)));
        assert_eq!(first, second);
    }

    /// One byte past it, it's data no other read gives.
    #[test]
    fn one_byte_past_its_limit_an_item_gets_data_no_other_read_gives() {
        let (patch, _) = custom_text_at_the_limit(1);

        let (first, second) = made_twice(&patch);

        assert!(!first.exact);
        assert_ne!(first.data, second.data);
    }

    /// Custom data whose `a` is a list of one compound, whose `a` is again
    /// such a list, `lists` lists deep, and the innermost compound's `a` is
    /// `payload`.
    fn lists_of_compounds(lists: usize, payload: NbtTag) -> DataComponentPatch {
        let key = || Mutf8String::from_string("a".into());
        let mut inner = payload;
        for _ in 0..lists {
            let compound = NbtCompound::from_values(vec![(key(), inner)]);
            inner = NbtTag::List(NbtList::Compound(vec![compound]));
        }
        custom_data(inner)
    }

    /// A list of compounds nested 250 lists deep (500 levels of NBT, within
    /// the 512 it allows) with a text of 256 KiB at the bottom: small to
    /// write, but each list is copied while it's written, at every level.
    /// It's measured before anything is written, so it gets data no other
    /// read gives. On a host thread, as a session reads it.
    #[test]
    fn a_list_of_compounds_nested_deep_gets_data_no_other_read_gives() {
        let (exact, differ) = on_a_host_thread(|| {
            let payload = NbtTag::String(Mutf8String::from_string("x".repeat(256 << 10)));
            let patch = lists_of_compounds(250, payload);
            let (first, second) = made_twice(&patch);
            (first.exact, first.data != second.data)
        });

        assert!(!exact);
        assert!(differ);
    }

    /// The same list only a few levels deep is written as ever.
    #[test]
    fn a_list_of_compounds_a_few_levels_deep_is_made_as_ever() {
        let payload = NbtTag::String(Mutf8String::from_string("x".repeat(256 << 10)));
        let patch = lists_of_compounds(4, payload);

        let (first, second) = made_twice(&patch);

        assert!(first.exact);
        assert_eq!(first, second);
    }

    /// `intangible_projectile`'s value is measured by its text, and is empty
    /// in vanilla: an empty one is made as ever, a large one is past the
    /// limit.
    #[rstest::rstest]
    #[case::empty(NbtCompound::new(), true)]
    #[case::large(NbtCompound::from_values(vec![(
        Mutf8String::from_string("a".into()),
        NbtTag::ByteArray(vec![0; 4096]),
    )]), false)]
    fn an_intangible_projectile_is_measured_by_its_text(
        #[case] value: NbtCompound,
        #[case] exact: bool,
    ) {
        let projectile = IntangibleProjectile::codec_read(&NbtTag::Compound(value)).unwrap();
        let mut patch = DataComponentPatch::default();
        patch.insert_component(
            DataComponentKind::IntangibleProjectile,
            Some(DataComponent::from(projectile)),
        );

        let (first, second) = made_twice(&patch);

        assert_eq!(first.exact, exact);
        assert_eq!(first == second, exact);
    }

    /// A read's items share its budget: once it's spent, an item within its
    /// own limits gets data no other read gives too, and the read never
    /// passes the budget.
    #[test]
    fn a_reads_items_past_its_budget_get_data_no_other_read_gives() {
        let payload = Mutf8String::from_string("x".repeat(ITEM_BYTES / 2));
        let patch = custom_data(NbtTag::String(payload));
        let mut budget = Budget::read();

        let made: Vec<Made> = (0..(READ_BYTES / ITEM_BYTES) * 4)
            .map(|_| data_within(&patch, &mut budget))
            .collect();

        let total: usize = made.iter().map(|made| made.data.len()).sum();
        assert!(total <= READ_BYTES, "{total}");
        assert!(made.first().unwrap().exact);
        assert!(!made.last().unwrap().exact);
    }
}
