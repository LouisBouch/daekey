//! Strucs associated with bindings.

use serde::{Deserialize, Serialize};

use crate::input::{KeyCode, Modifiers};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Id for an action.
#[derive(Serialize, Deserialize, Clone, Debug, Copy)]
pub struct ActionId(u64);
impl ActionId {
    pub fn new(id: u64) -> Self {
        ActionId(id)
    }
    pub fn id(&self) -> u64 {
        self.0
    }
}
/// What to do with the event if it is bound.
#[derive(Serialize, Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
pub enum BindingPolicy {
    /// Trigger the binding and then forward the key to the compositor.
    Forward,
    /// Trigger the binding but do no forward to compositor.
    Swallow,
}
impl Default for BindingPolicy {
    fn default() -> Self {
        Self::Swallow
    }
}
/// A struct that wraps what a binding needs.
#[derive(Debug, Copy, Clone)]
pub struct Binding {
    /// Key for the binding.
    pub key: KeyCode,
    /// Required modifiers for the binding.
    pub modifiers: BindingModifiers,
    /// Policy of the binding.
    pub policy: BindingPolicy,
    /// `true` if the binding should run when the client is paused.
    pub active_when_paused: bool,
    /// Id of the action for a press on the client side.
    pub on_press: Option<ActionId>,
    /// Id of the action for a release on the client side.
    pub on_release: Option<ActionId>,
}
impl Binding {
    fn into_parts(&self) -> (KeyCode, BindingModifiers, Edges) {
        let Binding {
            key,
            modifiers,
            policy,
            active_when_paused,
            on_press,
            on_release,
        } = *self;
        let edges = Edges {
            press: on_press,
            release: on_release,
            policy: policy,
            active_when_paused: active_when_paused,
        };
        (key, modifiers, edges)
    }
    fn from_parts(key: KeyCode, modifiers: BindingModifiers, edges: Edges) -> Self {
        let Edges {
            press: on_press,
            release: on_release,
            policy,
            active_when_paused,
        } = edges;
        Self {
            key,
            modifiers,
            policy,
            active_when_paused,
            on_press,
            on_release,
        }
    }
}
/// Bindings associated with each key.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Bindings(HashMap<KeyCode, ModifierMap<Edges>>);
impl Bindings {
    pub fn new() -> Self {
        Self(HashMap::new())
    }
    pub fn nb_bindings(&self) -> usize {
        let mut nb_bindings = 0;
        for mod_map in self.0.values() {
            nb_bindings += mod_map.exact.len() + mod_map.at_least.bindings.len();
        }
        nb_bindings
    }
    /// Insert binding into the struct.
    ///
    /// Returns previous [`Binding`] associated with key+modifiers, if any.
    pub fn insert(&mut self, binding: Binding) -> Option<Binding> {
        let (key, modifiers, edges) = binding.into_parts();
        let mod_map = self.0.entry(key).or_default();
        match modifiers {
            BindingModifiers::Exact(modifiers) => mod_map
                .insert_exact(modifiers, edges)
                .map(|edges| Binding::from_parts(key, BindingModifiers::Exact(modifiers), edges)),
            BindingModifiers::AtLeast {
                modifiers,
                priority,
            } => mod_map.insert_at_least(modifiers, edges, priority).map(
                |AtLeastBinding { priority, value }| {
                    Binding::from_parts(
                        key,
                        BindingModifiers::AtLeast {
                            modifiers,
                            priority,
                        },
                        value,
                    )
                },
            ),
        }
    }
    /// Collisions between at-least modifier bindings. Each map key represents a combination of
    /// modifiers with key that could be pressed.
    /// The associated value describes at-least modifier bindings that conflict with the pressed modifiers.
    /// Also contains collisions that are not yet present but that will be once the previous
    /// collisions are handled.
    ///
    /// For examplle, if Shift, Ctrl and Alt are bound, it will return
    /// that Shift+Ctrl collides with shift and ctrl, Ctrl+Alt collides with Ctrl and Alt and that Shift+Alt collide with Shift and Alt.
    /// It will also include Shift+Ctrl+Alt because without it,
    pub fn collisions(&self) -> HashMap<(KeyCode, Modifiers), HashSet<Modifiers>> {
        let mut map = HashMap::new();
        for (keycode, modifiers_map) in self.0.iter() {
            let collsions_map = modifiers_map.collisions();
            for (modifiers, collision_set) in collsions_map {
                map.insert((*keycode, modifiers), collision_set);
            }
        }
        map
    }
}
//TODO: Maybe make moudle from ModifierMap<T> with its content (not Edges cause its not its content
//before someone sets T to be Edges)

#[derive(Debug, PartialEq, Eq, Clone)]
enum BindState {
    Bound,
    ToBind,
}
#[derive(Debug, Copy, Clone)]
pub enum BindingModifiers {
    Exact(Modifiers),
    AtLeast { modifiers: Modifiers, priority: u32 },
}
/// Map of at-least and exact modifiers and their associated value.
#[derive(Serialize, Deserialize, Clone, Debug)]
struct ModifierMap<T> {
    /// Bindings for modifiers that must match exactly.
    exact: HashMap<Modifiers, T>,
    /// Bindings for modifiers that must match with at least these modifiers.
    at_least: AtLeastBindings<T>,
}
impl<T> ModifierMap<T> {
    pub fn new() -> Self {
        Default::default()
    }
    /// Insert exact bindings with associated [`Modifiers`].
    pub fn insert_exact(&mut self, modifiers: Modifiers, v: T) -> Option<T> {
        self.exact.insert(modifiers, v)
    }
    /// Insert at-least bindings with associated [`Modifiers`] and `priority`.
    pub fn insert_at_least(
        &mut self,
        modifiers: Modifiers,
        v: T,
        priority: u32,
    ) -> Option<AtLeastBinding<T>> {
        self.at_least.insert(modifiers, v, priority)
    }
    /// Collisions between at-least modifier bindings. Each map key represents a combination of
    /// modifiers with key that could be pressed.
    /// The associated value describes at-least modifier bindings that conflict with the pressed modifiers.
    /// Also contains collisions that are not yet present but that will be once the previous
    /// collisions are handled.
    ///
    /// For examplle, if Shift, Ctrl and Alt are bound, it will return
    /// that Shift+Ctrl collides with shift and ctrl, Ctrl+Alt collides with Ctrl and Alt and that Shift+Alt collide with Shift and Alt.
    /// It will also include Shift+Ctrl+Alt because without it,
    pub fn collisions(&self) -> HashMap<Modifiers, HashSet<Modifiers>> {
        let mut collisions: HashMap<Modifiers, HashSet<Modifiers>> = HashMap::new();
        let mut at_least_mod_layers: Vec<BTreeSet<(AtLeastKey, u32)>> = Vec::new();
        // Fill array with arrays of modifiers with the same modifier count.
        for (&AtLeastKey(modifiers), &AtLeastBinding { priority, value: _ }) in
            self.at_least.bindings.iter()
        {
            let count = modifiers.modifier_count() as usize;
            // Cannot conflict with no modifiers.
            if count == 0 {
                continue;
            }
            if at_least_mod_layers.len() < count {
                at_least_mod_layers.resize(count, BTreeSet::new());
            }
            at_least_mod_layers[count as usize - 1].insert((AtLeastKey(modifiers), priority));
        }
        // Build the collisions map between AtLeast bindings.
        let mut mod_layer_index = 0;
        while mod_layer_index < at_least_mod_layers.len() {
            let mod_layer = &at_least_mod_layers[mod_layer_index];
            let len = mod_layer.len();
            for (i, (AtLeastKey(mod_i), priority_i)) in
                mod_layer.iter().take(len.saturating_sub(1)).enumerate()
            {
                let start = i + 1;
                for (AtLeastKey(mod_o), priority_o) in mod_layer.iter().take(len).skip(start) {
                    if priority_i != priority_o {
                        continue;
                    }
                    if Self::union_collides(
                        *mod_i,
                        *mod_o,
                        *priority_i,
                        &at_least_mod_layers,
                        &self.exact,
                    ) {
                        collisions.entry(*mod_i).or_default().insert(*mod_o);
                        collisions.entry(*mod_o).or_default().insert(*mod_i);
                    }
                }
            }
            mod_layer_index += 1;
        }
        collisions
    }
    /// Checks whether the given exact and AtLeast modifiers prevent collisions for a specific modifiers union.
    /// If they do not prevent collisions, return `true`, if they do prevent collisions return `false`.
    ///
    /// Note that the modifiers must have the same count of individual modifiers.
    fn union_collides(
        a: Modifiers,
        b: Modifiers,
        priority: u32,
        at_least: &[BTreeSet<(AtLeastKey, u32)>],
        exact_bindings: &HashMap<Modifiers, T>,
    ) -> bool {
        let union = a | b;
        let ind_mod_count = a.modifier_count() as usize;

        // Checks if a more specific AtLeast binding already covers the modifiers.
        let has_at_least_cover = |modi: Modifiers| {
            let skip = ind_mod_count.saturating_sub(1);
            for tree in at_least
                .iter()
                .take(modi.modifier_count() as usize)
                .skip(skip)
            {
                if tree.iter().any(|(key, p)| {
                    modi.contains(key.0)
                        && (*p > priority || key.0.modifier_count() as usize > ind_mod_count)
                }) {
                    return true;
                }
            }
            false
        };
        let mut traversal = vec![union];
        let mut seen = HashSet::new();
        while let Some(modi) = traversal.pop() {
            if has_at_least_cover(modi) {
                continue;
            }
            if exact_bindings.contains_key(&modi) {
                for single_modifier in Modifiers::ALL_LIST {
                    if !modi.contains(single_modifier) {
                        let next = modi | single_modifier;
                        if seen.insert(next) {
                            traversal.push(next);
                        }
                    }
                }
            } else {
                return true;
            }
        }
        false
    }
}
impl<T> Default for ModifierMap<T> {
    fn default() -> Self {
        Self {
            exact: Default::default(),
            at_least: Default::default(),
        }
    }
}
#[derive(Serialize, Deserialize, Debug, Eq, PartialEq, Copy, Clone)]
struct AtLeastKey(Modifiers);
impl PartialOrd for AtLeastKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for AtLeastKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Sort in reverse order. First the [`Modifiers`] with more total modifiers and then
        // arbirtarily using the bitmap value.
        other
            .0
            .modifier_count()
            .cmp(&self.0.modifier_count())
            .then_with(|| self.0.bits().cmp(&other.0.bits()))
    }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
struct AtLeastBinding<T> {
    priority: u32,
    value: T,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
struct AtLeastBindings<T> {
    bindings: BTreeMap<AtLeastKey, AtLeastBinding<T>>,
}
impl<T> Default for AtLeastBindings<T> {
    fn default() -> Self {
        Self {
            bindings: Default::default(),
        }
    }
}
impl<T> AtLeastBindings<T> {
    fn new() -> Self {
        Default::default()
    }
    /// Add new modifiers bitmap with its binding.
    /// If it did not have this key present, `None` is returned.
    /// If it did have this key present, the value is updated, and the old one is returned.
    fn insert(
        &mut self,
        modifiers: Modifiers,
        value: T,
        priority: u32,
    ) -> Option<AtLeastBinding<T>> {
        self.bindings
            .insert(AtLeastKey(modifiers), AtLeastBinding { priority, value })
    }
    /// Check if key is already inserted.
    fn contains_key(&self, modifiers: &Modifiers) -> bool {
        self.bindings.contains_key(&AtLeastKey(*modifiers))
    }
    /// Get the first binding that matches, prioritizing bindings with more modifiers.
    fn find_match(&self, modifiers: Modifiers) -> Option<&T> {
        todo!()
        // for (&AtLeastKey(modi), v) in self.bindings.iter() {
        //     if modifiers.contains(modi) {
        //         return Some(&v.value);
        //     }
        // }
        // None
    }
}
/// The actions and policies associated with each edge of a key stroke (press and release).
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Edges {
    /// Action on press, if any.
    press: Option<ActionId>,
    /// Action on release, if any.
    release: Option<ActionId>,
    /// Policy of the binding.
    policy: BindingPolicy,
    /// Whether the binding should be active when the bindings are paused.
    active_when_paused: bool,
}
impl Default for Edges {
    fn default() -> Self {
        Self {
            press: Default::default(),
            release: Default::default(),
            policy: Default::default(),
            active_when_paused: false,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_colisions_three_single_and_one_double_modifiers() {
        let v = ();
        let mut bindings = ModifierMap::new();
        let shift = Modifiers::LEFT_SHIFT;
        let ctrl = Modifiers::LEFT_CTRL;
        let alt = Modifiers::LEFT_ALT;
        bindings.insert_at_least(shift, v, 0);
        bindings.insert_at_least(ctrl, v, 0);
        bindings.insert_at_least(alt, v, 0);
        bindings.insert_at_least(shift | ctrl, v, 0);
        bindings.insert_at_least(Modifiers::NONE, v, 0);

        let collisions = bindings.collisions();

        let alt_shift_ctrl_collision = collisions.get(&(shift | alt | ctrl)).unwrap();
        assert!(alt_shift_ctrl_collision.contains(&(shift | alt)));
        assert!(alt_shift_ctrl_collision.contains(&(shift | ctrl)));
        assert!(alt_shift_ctrl_collision.contains(&(alt | ctrl)));

        let alt_ctrl_collision = collisions.get(&(alt | ctrl)).unwrap();
        assert!(alt_ctrl_collision.contains(&alt));
        assert!(alt_ctrl_collision.contains(&ctrl));

        let shift_ctrl_collision = collisions.get(&(shift | ctrl));
        assert!(shift_ctrl_collision.is_none());
    }
    #[test]
    fn test_colisions_three_single_modifiers() {
        let v = ();
        let mut bindings = ModifierMap::new();
        let shift = Modifiers::LEFT_SHIFT;
        let ctrl = Modifiers::LEFT_CTRL;
        let alt = Modifiers::LEFT_ALT;
        bindings.insert_at_least(shift, v, 0);
        bindings.insert_at_least(ctrl, v, 0);
        bindings.insert_at_least(alt, v, 0);

        let collisions = bindings.collisions();

        let alt_ctrl_collision = collisions.get(&(alt | ctrl)).unwrap();
        assert!(alt_ctrl_collision.contains(&ctrl));
        assert!(alt_ctrl_collision.contains(&alt));

        let alt_shift_ctrl_collision = collisions.get(&(shift | alt | ctrl)).unwrap();
        assert!(alt_shift_ctrl_collision.contains(&(shift | ctrl)));
        assert!(alt_shift_ctrl_collision.contains(&(alt | ctrl)));
        assert!(alt_shift_ctrl_collision.contains(&(shift | alt)));
    }
    #[test]
    fn test_colisions_two_single_modifiers() {
        let v = ();
        let mut bindings = ModifierMap::new();
        let shift = Modifiers::LEFT_SHIFT;
        let ctrl = Modifiers::LEFT_CTRL;

        bindings.insert_at_least(shift, v, 0);
        bindings.insert_at_least(ctrl, v, 0);

        let collisions = bindings.collisions();
        let shift_ctrl_collision = collisions.get(&(shift | ctrl)).unwrap();
        assert!(shift_ctrl_collision.contains(&shift));
        assert!(shift_ctrl_collision.contains(&ctrl));
    }
}
