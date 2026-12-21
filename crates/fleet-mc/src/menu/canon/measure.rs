//! What writing an item's components through azalea's codec copies,
//! counted by reference before anything is written (Plan.md P17.20).
//!
//! The codec writes most values where they are, and the meter in
//! [`super`] bounds what it writes. Some values it copies before it writes
//! them, and a part nested in several of them is copied once by each:
//!
//! - a text, whole and then its style and siblings, at every level of it;
//! - a list of NBT, at every level of it, each element as a tag of its own;
//! - the block predicates of `can_place_on` and `can_break`, a holder set's
//!   list, a map of enchantments or of a block state's properties, and a
//!   sign's four lines, once.
//!
//! So a part costs its size times one more than the copies above it, and an
//! item costs the sum of its parts. The walk stops as soon as that passes
//! its limit, so it costs no more than the limit, and it goes no deeper than
//! [`DEEPEST`] levels. [`Tally::component`] names every component kind, so
//! a kind azalea adds doesn't compile until it's measured here.
//!
//! The one value whose parts aren't public, `intangible_projectile`'s
//! (vanilla's is empty), is measured by its `Debug` text, which shows every
//! part, and only while that's at most [`OPAQUE`] characters.

use core::fmt::{self, Write as _};
use core::mem::{size_of, size_of_val};

use azalea::FormattedText;
use azalea::Identifier;
use azalea::buf::AzBuf;
use azalea::chat::click_event::ClickEvent;
use azalea::chat::component::object::ObjectInfo;
use azalea::chat::component::score::ScoreName;
use azalea::chat::component::translatable::PrimitiveOrComponent;
use azalea::chat::hover_event::HoverEvent;
use azalea::chat::style::Style;
use azalea::protocol::simdnbt::owned::{NbtCompound, NbtList, NbtTag};
use azalea::registry::data::Enchantment;
use azalea::registry::item::components::patch::{DataComponentPatch, DataComponents};
use azalea::registry::item::components::{
    AdventureModePredicate, AttributeModifierDisplay, AttributeModifiers, Bees, BlockState,
    BlockStateValueMatcher, BlocksAttacks, DataComponent, DataComponentPartialPredicateKind,
    PaintingVariant, PotDecorations, SignText, Trim, WrittenBookContent,
};
use azalea::registry::item::consume_effect::ConsumeEffect;
use azalea::registry::item::template::ItemStackTemplate;
use azalea::registry::{Holder, HolderSet, Registry};

/// The deepest the walk goes: deeper than any item azalea reads.
const DEEPEST: usize = 1_024;

/// The longest `Debug` text of a value measured by it.
const OPAQUE: usize = 256;

/// The component kinds `$kind`, whatever their value.
macro_rules! kinds {
    {$($kind:ident)*} => { $(DataComponent::$kind(_))|* };
}

/// The walk passed its limit, or [`DEEPEST`].
struct Over;

/// What the codec copies of `patch` while it writes it, if that's within
/// `limit`: `Ok` with the count, or `Err` with what the walk spent before it
/// stopped, never more than `limit`.
pub(super) fn copies(patch: &DataComponentPatch, limit: usize) -> Result<usize, usize> {
    let mut tally = Tally { spent: 0, limit };
    match tally.patch(patch, At::TOP) {
        Ok(()) => Ok(tally.spent),
        Err(Over) => Err(tally.spent.min(limit)),
    }
}

/// Where a part is: how many times it's handled (once written, and once
/// for each copy above it) and how deep it is.
#[derive(Debug, Clone, Copy)]
struct At {
    times: usize,
    depth: usize,
}

impl At {
    const TOP: Self = Self { times: 1, depth: 0 };

    /// A part the codec copies `copies` more times.
    const fn copied(self, copies: usize) -> Self {
        Self {
            times: self.times.saturating_add(copies),
            depth: self.depth,
        }
    }

    /// One level deeper.
    fn deeper(self) -> Result<Self, Over> {
        let depth = self.depth.saturating_add(1);
        if depth > DEEPEST {
            return Err(Over);
        }
        Ok(Self { depth, ..self })
    }
}

/// The copies counted so far, against a limit.
struct Tally {
    spent: usize,
    limit: usize,
}

impl Tally {
    /// Counts `bytes` handled `at.times` times.
    fn add(&mut self, bytes: usize, at: At) -> Result<(), Over> {
        self.spent = self.spent.saturating_add(bytes.saturating_mul(at.times));
        if self.spent > self.limit {
            return Err(Over);
        }
        Ok(())
    }

    fn patch(&mut self, patch: &DataComponentPatch, at: At) -> Result<(), Over> {
        let at = at.deeper()?;
        for (_, component) in patch.iter() {
            self.add(size_of::<Option<DataComponent>>(), at)?;
            if let Some(component) = component {
                self.component(component, at)?;
            }
        }
        Ok(())
    }

    fn components(&mut self, components: &DataComponents, at: At) -> Result<(), Over> {
        let at = at.deeper()?;
        // The codec's own list of them: each one shared, none copied.
        let listed = Box::<[DataComponent]>::from(components);
        listed
            .iter()
            .try_for_each(|component| self.component(component, at))
    }

    fn template(&mut self, item: &ItemStackTemplate, at: At) -> Result<(), Over> {
        self.add(size_of::<ItemStackTemplate>(), at)?;
        self.patch(&item.component_patch, at)
    }

    /// A component, by its kind.
    fn component(&mut self, component: &DataComponent, at: At) -> Result<(), Over> {
        match component {
            DataComponent::CustomData(data) => self.compound(&data.0, at),
            DataComponent::IntangibleProjectile(projectile) => self.opaque(&**projectile, at),
            DataComponent::MapDecorations(map) => self.compound(&map.decorations, at),
            DataComponent::DebugStickState(state) => self.compound(&state.properties, at),
            DataComponent::EntityData(entity) => self.compound(&entity.data, at),
            DataComponent::BucketEntityData(entity) => self.compound(&entity.entity, at),
            DataComponent::BlockEntityData(entity) => self.compound(&entity.data, at),
            DataComponent::Recipes(recipes) => self.nbt(&recipes.recipes, at),
            DataComponent::Lock(lock) => self.nbt(&lock.data, at),
            DataComponent::ContainerLoot(loot) => self.nbt(&loot.data, at),
            DataComponent::DispenseBehavior(behavior) => self.nbt(&behavior.data, at),
            DataComponent::Bees(bees) => self.bees(bees, at),
            DataComponent::CustomName(name) => self.text(&name.name, at),
            DataComponent::ItemName(name) => self.text(&name.name, at),
            DataComponent::Lore(lore) => self.texts(&lore.lines, at),
            DataComponent::WrittenBookContent(book) => self.book(book, at),
            DataComponent::AttributeModifiers(modifiers) => self.modifiers(modifiers, at),
            DataComponent::Instrument(instrument) => {
                self.texts(direct(&instrument.value).map(|it| &it.description), at)
            }
            DataComponent::JukeboxPlayable(playable) => {
                self.texts(direct(&playable.value).map(|song| &song.description), at)
            }
            DataComponent::PaintingVariant(painting) => self.painting(painting, at),
            DataComponent::Trim(trim) => self.trim(trim, at),
            DataComponent::ProvidesTrimMaterial(provides) => {
                self.texts(direct(&provides.value).map(|it| &it.description), at)
            }
            DataComponent::SignTextFront(sign) => self.sign(&sign.value, at),
            DataComponent::SignTextBack(sign) => self.sign(&sign.value, at),
            DataComponent::ChargedProjectiles(projectiles) => self.items(&projectiles.items, at),
            DataComponent::BundleContents(bundle) => self.items(&bundle.items, at),
            DataComponent::PotDecorations(pot) => self.pot(pot, at),
            DataComponent::Container(container) => self.items(container.items.iter().flatten(), at),
            DataComponent::UseRemainder(remainder) => self.template(&remainder.convert_into, at),
            DataComponent::SulfurCubeContent(content) => {
                self.template(&content.absorbed_block_item_stack, at)
            }
            DataComponent::CanPlaceOn(can) => self.predicates(&can.predicate, at),
            DataComponent::CanBreak(can) => self.predicates(&can.predicate, at),
            DataComponent::Enchantments(enchanted) => self.levels(enchanted.levels.len(), at),
            DataComponent::StoredEnchantments(stored) => self.levels(stored.enchantments.len(), at),
            DataComponent::BlockState(state) => self.block_state(state, at),
            // A holder set's list is copied whole before it's written.
            DataComponent::Tool(tool) => {
                (tool.rules.iter()).try_for_each(|rule| self.holder_set(&rule.blocks, at))
            }
            DataComponent::Repairable(repairable) => self.holder_set(&repairable.items, at),
            DataComponent::DamageResistant(resistant) => self.holder_set(&resistant.types, at),
            DataComponent::Equippable(equippable) => (equippable.allowed_entities.iter())
                .try_for_each(|entities| self.holder_set(entities, at)),
            DataComponent::BlocksAttacks(blocks) => self.blocks_attacks(blocks, at),
            DataComponent::ProvidesBannerPatterns(patterns) => self.holder_set(&patterns.key, at),
            DataComponent::MobVisibility(visibility) => {
                self.holder_set(&visibility.targeting_entity_types, at)
            }
            DataComponent::Consumable(consumable) => {
                self.effects(&consumable.on_consume_effects, at)
            }
            DataComponent::DeathProtection(protection) => {
                self.effects(&protection.death_effects, at)
            }
            // Written where they are, each value through the meter.
            kinds! {
                MaxStackSize MaxDamage Damage Unbreakable UseEffects MinimumAttackCharge
                DamageType ItemModel Rarity CustomModelData TooltipDisplay RepairCost
                CreativeSlotLock EnchantmentGlintOverride Food UseCooldown Weapon AttackRange
                Enchantable Glider TooltipStyle PiercingWeapon KineticWeapon AttackAnimation
                InteractAnimation AdditionalTradeCost BlockTransformer VillagerFood Dye
                DyedColor MapId MapPostProcessing PotionContents PotionDurationScale
                SuspiciousStewEffects WritableBookContent OminousBottleAmplifier
                LodestoneTracker FireworkExplosion Fireworks Profile NoteBlockSound
                BannerPatterns BaseColor BreakSound Compostable CookingFuel BrewingFuel
                VillagerVariant WolfVariant WolfSoundVariant WolfCollar FoxVariant SalmonSize
                ParrotVariant TropicalFishPattern TropicalFishBaseColor TropicalFishPatternColor
                MooshroomVariant RabbitVariant PigVariant PigSoundVariant CowVariant
                CowSoundVariant ChickenVariant ChickenSoundVariant ZombieNautilusVariant
                FrogVariant HorseVariant LlamaVariant AxolotlVariant CatVariant CatSoundVariant
                CatCollar SheepColor ShulkerColor ProvidesPotteryPattern Waxed CushionColor
            } => Ok(()),
        }
    }

    /// A value measured by its `Debug` text of `len` characters: at most
    /// `len` parts, each at most `len` deep and its text within it.
    fn opaque(&mut self, value: &impl fmt::Debug, at: At) -> Result<(), Over> {
        let mut text = Short(0);
        write!(text, "{value:?}").map_err(|_| Over)?;
        let len = text.0;
        self.add(
            len.saturating_mul(len)
                .saturating_mul(size_of::<NbtTag>() + 1),
            at,
        )
    }

    fn items<'a>(
        &mut self,
        items: impl IntoIterator<Item = &'a ItemStackTemplate>,
        at: At,
    ) -> Result<(), Over> {
        items
            .into_iter()
            .try_for_each(|item| self.template(item, at))
    }

    fn book(&mut self, book: &WrittenBookContent, at: At) -> Result<(), Over> {
        self.add(book.title.raw.len() + book.author.len(), at)?;
        for page in &book.pages {
            self.texts(Some(&page.raw).into_iter().chain(&page.filtered), at)?;
        }
        Ok(())
    }

    fn modifiers(&mut self, modifiers: &AttributeModifiers, at: At) -> Result<(), Over> {
        for entry in &modifiers.modifiers {
            self.add(identifier(&entry.modifier.id), at)?;
            match &entry.display {
                AttributeModifierDisplay::Override { text } => self.text(text, at)?,
                AttributeModifierDisplay::Default | AttributeModifierDisplay::Hidden => {}
            }
        }
        Ok(())
    }

    /// `can_place_on`'s and `can_break`'s predicates, copied whole before
    /// they're written.
    fn predicates(&mut self, predicate: &AdventureModePredicate, at: At) -> Result<(), Over> {
        let at = at.deeper()?.copied(1);
        for predicate in &predicate.predicates {
            self.add(size_of_val(predicate), at)?;
            if let Some(blocks) = &predicate.blocks {
                self.holder_set(blocks, at)?;
            }
            for property in predicate.properties.iter().flatten() {
                let value = match &property.value_matcher {
                    BlockStateValueMatcher::Exact { value } => value.len(),
                    BlockStateValueMatcher::Range { min, max } => {
                        min.as_ref().map_or(0, String::len) + max.as_ref().map_or(0, String::len)
                    }
                };
                self.add(size_of_val(property) + property.name.len() + value, at)?;
            }
            if let Some(nbt) = &predicate.nbt {
                self.nbt(nbt, at)?;
            }
            self.components(&predicate.components.exact, at)?;
            for partial in &predicate.components.partial {
                match partial {
                    DataComponentPartialPredicateKind::Predicate(it) => self.nbt(&it.value, at)?,
                    DataComponentPartialPredicateKind::Any(it) => self.nbt(&it.value, at)?,
                }
            }
        }
        Ok(())
    }

    fn holder_set<R: Registry, E: Clone + 'static>(
        &mut self,
        set: &HolderSet<R, E>,
        at: At,
    ) -> Result<(), Over> {
        match set {
            HolderSet::Direct { contents } => {
                self.add(size_of_val(contents.as_slice()), at.copied(1))
            }
            HolderSet::Named(_) => self.add(size_of_val(set), at),
        }
    }

    fn bees(&mut self, bees: &Bees, at: At) -> Result<(), Over> {
        (bees.occupants.iter()).try_for_each(|bee| self.compound(&bee.entity_data.data, at))
    }

    fn painting(&mut self, painting: &PaintingVariant, at: At) -> Result<(), Over> {
        let variant = direct(&painting.variant);
        let texts = variant.into_iter().flat_map(|it| [&it.title, &it.author]);
        self.texts(texts.flatten(), at)
    }

    fn trim(&mut self, trim: &Trim, at: At) -> Result<(), Over> {
        self.texts(direct(&trim.material).map(|it| &it.description), at)?;
        self.texts(direct(&trim.pattern).map(|it| &it.description), at)
    }

    fn pot(&mut self, pot: &PotDecorations, at: At) -> Result<(), Over> {
        let sides = [&pot.back, &pot.left, &pot.right, &pot.front];
        self.items(sides.into_iter().flatten(), at)
    }

    /// Enchantments and their levels: a map, copied whole before it's
    /// written.
    fn levels(&mut self, levels: usize, at: At) -> Result<(), Over> {
        self.add(size_of::<(Enchantment, i32)>() * levels, at.copied(1))
    }

    /// Block state properties: a map, copied whole before it's written.
    fn block_state(&mut self, state: &BlockState, at: At) -> Result<(), Over> {
        (state.properties.iter()).try_for_each(|(name, value)| {
            let size = size_of::<(String, String)>() + name.len() + value.len();
            self.add(size, at.copied(1))
        })
    }

    fn blocks_attacks(&mut self, blocks: &BlocksAttacks, at: At) -> Result<(), Over> {
        (blocks.damage_reductions.iter())
            .filter_map(|reduction| reduction.kind.as_ref())
            .chain(&blocks.bypassed_by)
            .try_for_each(|kinds| self.holder_set(kinds, at))
    }

    fn effects(&mut self, effects: &[ConsumeEffect], at: At) -> Result<(), Over> {
        effects.iter().try_for_each(|effect| match effect {
            ConsumeEffect::RemoveEffects { effects } => self.holder_set(effects, at),
            ConsumeEffect::ApplyEffects { .. }
            | ConsumeEffect::ClearAllEffects
            | ConsumeEffect::TeleportRandomly { .. }
            | ConsumeEffect::PlaySound { .. } => Ok(()),
        })
    }

    /// A sign's lines, each list of four copied before it's written.
    fn sign(&mut self, sign: &SignText, at: At) -> Result<(), Over> {
        let lines = sign.messages.iter();
        self.texts(
            lines.chain(sign.filtered_messages.iter().flatten()),
            at.copied(1),
        )
    }

    fn texts<'a>(
        &mut self,
        texts: impl IntoIterator<Item = &'a FormattedText>,
        at: At,
    ) -> Result<(), Over> {
        texts.into_iter().try_for_each(|text| self.text(text, at))
    }

    /// A text: copied whole, then its style and siblings once more, at
    /// every level.
    fn text(&mut self, text: &FormattedText, at: At) -> Result<(), Over> {
        let at = at.deeper()?.copied(2);
        self.add(size_of::<FormattedText>() + size_of::<Style>(), at)?;
        let base = match text {
            FormattedText::Text(text) => {
                self.add(text.text.len(), at)?;
                &text.base
            }
            FormattedText::Translatable(translatable) => {
                let fallback = translatable.fallback.as_ref().map_or(0, String::len);
                let args = size_of_val(translatable.args.as_slice());
                self.add(translatable.key.len() + fallback + args, at)?;
                for arg in &translatable.args {
                    match arg {
                        PrimitiveOrComponent::String(arg) => self.add(arg.len(), at)?,
                        PrimitiveOrComponent::FormattedText(arg) => self.text(arg, at)?,
                        PrimitiveOrComponent::Short(_)
                        | PrimitiveOrComponent::Integer(_)
                        | PrimitiveOrComponent::Long(_)
                        | PrimitiveOrComponent::Float(_)
                        | PrimitiveOrComponent::Double(_)
                        | PrimitiveOrComponent::Boolean(_) => {}
                    }
                }
                &translatable.base
            }
            FormattedText::Keybind(keybind) => {
                self.add(keybind.keybind.len(), at)?;
                &keybind.base
            }
            FormattedText::Score(score) => {
                let name = match &score.score.name {
                    ScoreName::String(name) => name.len(),
                    ScoreName::EntitySelector(_) => 0,
                };
                self.add(name + score.score.objective.len(), at)?;
                &score.base
            }
            FormattedText::Selector(selector) => {
                self.texts(selector.separator.as_deref(), at)?;
                &selector.base
            }
            FormattedText::Nbt(nbt) => {
                self.add(nbt.nbt.len(), at)?;
                self.texts(nbt.separator.as_deref(), at)?;
                &nbt.base
            }
            FormattedText::Object(object) => {
                if let ObjectInfo::Atlas { atlas, sprite } = &object.object {
                    self.add(
                        atlas.as_ref().map_or(0, identifier) + identifier(sprite),
                        at,
                    )?;
                }
                self.texts(object.fallback.as_deref(), at)?;
                &object.base
            }
        };
        self.add(size_of_val(base.siblings.as_slice()), at)?;
        self.texts(&base.siblings, at)?;
        self.style(&base.style, at)
    }

    fn style(&mut self, style: &Style, at: At) -> Result<(), Over> {
        let color = (style.color.as_ref()).and_then(|color| color.name.as_ref());
        let texts = [color, style.insertion.as_ref(), style.font.as_ref()];
        self.add(texts.into_iter().flatten().map(String::len).sum(), at)?;
        match &style.click_event {
            Some(
                ClickEvent::OpenUrl { url: text }
                | ClickEvent::OpenFile { path: text }
                | ClickEvent::RunCommand { command: text }
                | ClickEvent::SuggestCommand { command: text }
                | ClickEvent::CopyToClipboard { value: text },
            ) => self.add(text.len(), at)?,
            Some(ClickEvent::Custom { id, payload }) => {
                self.add(id.len(), at)?;
                self.nbt(payload, at)?;
            }
            Some(
                ClickEvent::ShowDialog {} | ClickEvent::ChangePage { .. } | ClickEvent::Unknown,
            )
            | None => {}
        }
        match &style.hover_event {
            Some(HoverEvent::ShowText { value } | HoverEvent::ShowEntity { name: value, .. }) => {
                self.text(value, at)
            }
            Some(HoverEvent::ShowItem {} | HoverEvent::Unknown) | None => Ok(()),
        }
    }

    fn nbt(&mut self, tag: &NbtTag, at: At) -> Result<(), Over> {
        let heap = match tag {
            NbtTag::Byte(_)
            | NbtTag::Short(_)
            | NbtTag::Int(_)
            | NbtTag::Long(_)
            | NbtTag::Float(_)
            | NbtTag::Double(_) => 0,
            NbtTag::ByteArray(values) => values.len(),
            NbtTag::String(text) => text.len(),
            NbtTag::IntArray(values) => size_of_val(values.as_slice()),
            NbtTag::LongArray(values) => size_of_val(values.as_slice()),
            NbtTag::List(list) => return self.list(list, at),
            NbtTag::Compound(compound) => return self.compound(compound, at),
        };
        self.add(size_of::<NbtTag>() + heap, at)
    }

    fn compound(&mut self, compound: &NbtCompound, at: At) -> Result<(), Over> {
        let at = at.deeper()?;
        self.add(size_of::<NbtCompound>(), at)?;
        for (key, value) in compound.iter() {
            self.add(size_of::<NbtTag>() + key.len(), at)?;
            self.nbt(value, at)?;
        }
        Ok(())
    }

    /// A list of NBT: copied whole, each element as a tag of its own, while
    /// it's written.
    fn list(&mut self, list: &NbtList, at: At) -> Result<(), Over> {
        let at = at.deeper()?.copied(1);
        let tag = size_of::<NbtTag>();
        let tags = |count: usize| tag.saturating_mul(count);
        match list {
            NbtList::Empty => self.add(size_of::<NbtList>(), at),
            NbtList::Byte(values) => self.add(tags(values.len()), at),
            NbtList::Short(values) => self.add(tags(values.len()), at),
            NbtList::Int(values) => self.add(tags(values.len()), at),
            NbtList::Long(values) => self.add(tags(values.len()), at),
            NbtList::Float(values) => self.add(tags(values.len()), at),
            NbtList::Double(values) => self.add(tags(values.len()), at),
            NbtList::ByteArray(arrays) => {
                (arrays.iter()).try_for_each(|array| self.add(tag + array.len(), at))
            }
            NbtList::String(texts) => {
                (texts.iter()).try_for_each(|text| self.add(tag + text.len(), at))
            }
            NbtList::IntArray(arrays) => (arrays.iter())
                .try_for_each(|array| self.add(tag + size_of_val(array.as_slice()), at)),
            NbtList::LongArray(arrays) => (arrays.iter())
                .try_for_each(|array| self.add(tag + size_of_val(array.as_slice()), at)),
            NbtList::List(lists) => {
                self.add(tags(lists.len()), at)?;
                lists.iter().try_for_each(|list| self.list(list, at))
            }
            NbtList::Compound(compounds) => {
                self.add(tags(compounds.len()), at)?;
                (compounds.iter()).try_for_each(|compound| self.compound(compound, at))
            }
        }
    }
}

/// A count of characters written, refused past [`OPAQUE`].
struct Short(usize);

impl fmt::Write for Short {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0 = self.0.saturating_add(text.len());
        if self.0 > OPAQUE {
            return Err(fmt::Error);
        }
        Ok(())
    }
}

/// A holder's own value, if it isn't a registry's.
const fn direct<R: Registry, D: AzBuf>(holder: &Holder<R, D>) -> Option<&D> {
    match holder {
        Holder::Direct(value) => Some(value),
        Holder::Reference(_) => None,
    }
}

/// An identifier's text, as the codec writes it.
fn identifier(identifier: &Identifier) -> usize {
    identifier.namespace().len() + identifier.path().len() + 1
}
