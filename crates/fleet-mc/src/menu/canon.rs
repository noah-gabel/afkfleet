//! An item's components in one canonical form: [`ItemData`] (ADR-0050,
//! B3; Plan.md P17.16).
//!
//! Each component is written through azalea's own codec, which names every
//! value by its identifier, so no registry is needed: an item reads the
//! same inside a world and outside one, as a merchant's offers are. The
//! codec writes into [`Canon`], a tree in which every map is sorted, at every
//! level: an enchantment map, a block state's properties, a compound of
//! custom data, and the components of an item inside a shulker box or a
//! bundle. The tree is then written out once, each value with its kind and
//! its length, so two different trees never give the same bytes.
//!
//! A parent holds its children by reference, never by copy, and the tree is
//! written out in one pass. Only a map's sort costs more than its size: its
//! entries are compared, `k log k` times for `k` of them.
//!
//! A component the codec can't write gets bytes no other read gives, so the
//! click guard refuses a click on it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use azalea::codec::error::{ReadError, ReadResult, WriteError, WriteResult};
use azalea::codec::number::Number;
use azalea::codec::{Codec, Ops};
use azalea::registry::item::components::patch::DataComponentPatch;
use fleet_core::script::menu::ItemData;

/// Every data component of an item, in one encoding whatever order they
/// came in at any level: each by its kind's identifier (a removed one with
/// a `!` before it), sorted, then its value.
pub(super) fn data(patch: &DataComponentPatch) -> ItemData {
    let mut entries: Vec<(Canon, Canon)> = patch
        .iter()
        .map(|(kind, component)| match component {
            Some(component) => (
                Canon::text(kind.to_str()),
                value(component.codec_write_value::<Canon>()),
            ),
            None => (
                Canon::text(&format!("!{}", kind.to_str())),
                Canon::node(Node::Map(Box::default())),
            ),
        })
        .collect();
    entries.sort_unstable();
    let mut bytes = Vec::new();
    for (kind, component) in &entries {
        kind.write(&mut bytes);
        component.write(&mut bytes);
    }
    ItemData::new(bytes)
}

/// A component's value as written, or, when the codec couldn't write it,
/// one no other call gives.
fn value(written: WriteResult<Canon>) -> Canon {
    written.unwrap_or_else(|_| {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Canon::node(Node::Unique(NEXT.fetch_add(1, Ordering::Relaxed)))
    })
}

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

/// Every constructor azalea's codec writes with, none of them failing; the
/// readers are the trait's own, which refuse.
impl Ops for Canon {
    type List = Vec<Self>;
    type Map = Vec<(Self, Self)>;

    fn create_number(n: Number) -> WriteResult<Self> {
        Ok(Self::node(number(n)))
    }

    fn create_boolean(v: bool) -> WriteResult<Self> {
        Ok(Self::node(Node::Boolean(v)))
    }

    fn create_list(list: &[Self]) -> WriteResult<Self> {
        Ok(Self::node(Node::List(list.into())))
    }

    fn create_map(map: &[(Self, Self)]) -> WriteResult<Self> {
        let mut entries: Box<[(Self, Self)]> = map.into();
        entries.sort_unstable();
        Ok(Self::node(Node::Map(entries)))
    }

    fn create_string(v: &str) -> WriteResult<Self> {
        Ok(Self::text(v))
    }

    fn create_byte_list(v: &[u8]) -> WriteResult<Self> {
        Ok(Self::node(Node::Bytes(v.into())))
    }

    fn create_int_list(v: &[i32]) -> WriteResult<Self> {
        Ok(Self::node(Node::Ints(v.into())))
    }

    fn create_long_list(v: &[i64]) -> WriteResult<Self> {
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
}
