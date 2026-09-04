use std::{any::Any, fmt, sync::Arc};

use bevy::prelude::Color;
use enumset::{EnumSet, EnumSetType};
use smol_str::SmolStr;

use super::GraphTypeSystem;

/// A slash-separated path in a Graph Type's category tree.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Category(SmolStr);

impl Category {
    pub fn new(path: impl Into<SmolStr>) -> Self {
        let path = path.into();
        assert!(!path.is_empty(), "a type category cannot be empty");
        assert!(
            path.split('/').all(|segment| !segment.is_empty()),
            "a type category cannot contain an empty path segment"
        );
        Self(path)
    }

    pub fn as_str(&self) -> &str { &self.0 }

    /// Returns true for this exact category and any category below it.
    pub fn contains(&self, candidate: &Self) -> bool {
        candidate == self
            || candidate
                .as_str()
                .strip_prefix(self.as_str())
                .is_some_and(|suffix| suffix.starts_with('/'))
    }
}

impl fmt::Display for Category {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// The concrete type contract implemented by each Graph Type's type enum.
pub trait GraphType: EnumSetType + Copy + Default + fmt::Display + Send + Sync + 'static {
    type System: GraphTypeSystem<Type = Self>;

    fn category(self) -> Category;
    fn color(self) -> Color;
    fn is_literal(self) -> bool;
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PortType<T: GraphType> {
    pub constraint: TypeConstraint<T>,
    pub array:      bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TypeConstraint<T: GraphType> {
    Any,
    Exact(T),
    AnyOf(EnumSet<T>),
    Category(Category),
}

impl<T: GraphType> PortType<T> {
    pub fn any() -> Self {
        Self {
            constraint: TypeConstraint::Any,
            array:      false,
        }
    }

    pub fn any_array() -> Self {
        Self {
            constraint: TypeConstraint::Any,
            array:      true,
        }
    }

    pub fn exact(ty: T) -> Self {
        Self {
            constraint: TypeConstraint::Exact(ty),
            array:      false,
        }
    }

    pub fn exact_array(ty: T) -> Self {
        Self {
            constraint: TypeConstraint::Exact(ty),
            array:      true,
        }
    }

    pub fn any_of(set: EnumSet<T>) -> Self {
        Self {
            constraint: TypeConstraint::AnyOf(set),
            array:      false,
        }
    }

    pub fn category(category: impl Into<SmolStr>) -> Self {
        Self {
            constraint: TypeConstraint::Category(Category::new(category)),
            array:      false,
        }
    }

    pub fn candidates(&self) -> EnumSet<T> {
        match &self.constraint {
            TypeConstraint::Any => EnumSet::all(),
            TypeConstraint::Exact(ty) => EnumSet::only(*ty),
            TypeConstraint::AnyOf(set) => *set,
            TypeConstraint::Category(category) => EnumSet::<T>::all()
                .iter()
                .filter(|ty: &T| category.contains(&ty.category()))
                .collect(),
        }
    }

    pub fn erase(self) -> ErasedPortType {
        ErasedPortType {
            graph_type:   <T::System as GraphTypeSystem>::ID.into(),
            array:        self.array,
            value:        Arc::new(self),
            color:        erased_color::<T>,
            label:        erased_label::<T>,
            literal:      erased_literal::<T>,
            literal_type: None,
        }
    }
}

impl<T: GraphType> Default for PortType<T> {
    fn default() -> Self { Self::exact(T::default()) }
}

/// Object-safe port representation used by reflected nodes and the shared editor.
#[derive(Clone)]
pub struct ErasedPortType {
    graph_type:   SmolStr,
    array:        bool,
    value:        Arc<dyn Any + Send + Sync>,
    color:        fn(&dyn Any) -> Color,
    label:        fn(&dyn Any) -> String,
    literal:      fn(&dyn Any) -> bool,
    literal_type: Option<SmolStr>,
}

impl fmt::Debug for ErasedPortType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ErasedPortType")
            .field("graph_type", &self.graph_type)
            .field("type", &self.label())
            .finish()
    }
}

impl ErasedPortType {
    pub fn graph_type(&self) -> &str { &self.graph_type }

    pub fn graph_type_name(&self) -> &str { &self.graph_type }

    pub fn is_array(&self) -> bool { self.array }

    pub fn color(&self) -> Color { (self.color)(self.value.as_ref()) }

    pub fn label(&self) -> String { (self.label)(self.value.as_ref()) }

    pub fn is_literal(&self) -> bool { (self.literal)(self.value.as_ref()) }

    pub fn downcast<T: GraphType>(&self) -> Option<&PortType<T>> { self.value.downcast_ref() }

    pub fn dynamic(
        graph_type: impl Into<SmolStr>,
        constraint: DynamicTypeConstraint,
        array: bool,
        color: Color,
        literal: bool,
        literal_type: Option<SmolStr>,
    ) -> Self {
        Self {
            graph_type: graph_type.into(),
            array,
            value: Arc::new(constraint),
            color: move_color,
            label: dynamic_label,
            literal: dynamic_literal,
            literal_type,
        }
        .with_dynamic_display(color, literal)
    }

    fn with_dynamic_display(mut self, color: Color, literal: bool) -> Self {
        self.value = Arc::new(DynamicPortDisplay {
            constraint: self
                .value
                .downcast_ref::<DynamicTypeConstraint>()
                .expect("dynamic constraint")
                .clone(),
            color,
            literal,
        });
        self
    }

    pub fn dynamic_constraint(&self) -> Option<&DynamicTypeConstraint> {
        self.value
            .downcast_ref::<DynamicPortDisplay>()
            .map(|display| &display.constraint)
    }

    pub fn literal_type(&self) -> Option<&str> { self.literal_type.as_deref() }

    /// A placeholder value, never meant to be negotiated against or rendered -- exists solely so
    /// components embedding an `ErasedPortType` (e.g. `node::PortAnchor`) can implement `Default`,
    /// which Bevy's `bsn!`/`FromTemplate` machinery requires even when every field is set
    /// explicitly at spawn time (the same reason components wrapping a bare `Entity` default to
    /// `Entity::PLACEHOLDER` elsewhere in the editor). Always immediately overwritten by the real
    /// value from the node's own port descriptor.
    pub fn placeholder() -> Self { PortType::<PlaceholderGraphType>::any().erase() }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DynamicTypeConstraint {
    Any,
    Exact(SmolStr),
    AnyOf(Vec<SmolStr>),
    Category(Category),
}

#[derive(Clone)]
struct DynamicPortDisplay {
    constraint: DynamicTypeConstraint,
    color:      Color,
    literal:    bool,
}

fn move_color(value: &dyn Any) -> Color {
    value.downcast_ref::<DynamicPortDisplay>().unwrap().color
}
fn dynamic_label(value: &dyn Any) -> String {
    match &value
        .downcast_ref::<DynamicPortDisplay>()
        .unwrap()
        .constraint
    {
        DynamicTypeConstraint::Any => "Any".into(),
        DynamicTypeConstraint::Exact(value) => value.to_string(),
        DynamicTypeConstraint::AnyOf(values) => values.join(" | "),
        DynamicTypeConstraint::Category(category) => category.to_string(),
    }
}
fn dynamic_literal(value: &dyn Any) -> bool {
    value.downcast_ref::<DynamicPortDisplay>().unwrap().literal
}

impl Default for ErasedPortType {
    fn default() -> Self { Self::placeholder() }
}

/// Backs [`ErasedPortType::placeholder`] -- not exported, since it isn't a real Graph Type's type
/// system and has exactly one purpose (see that method's docs).
#[derive(Debug, Default, enumset::EnumSetType)]
enum PlaceholderGraphType {
    #[default]
    Unknown,
}

impl fmt::Display for PlaceholderGraphType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("placeholder")
    }
}

impl GraphType for PlaceholderGraphType {
    type System = PlaceholderGraphTypeSystem;

    fn category(self) -> Category { Category::new("placeholder") }

    fn color(self) -> Color { Color::WHITE }

    fn is_literal(self) -> bool { false }
}

struct PlaceholderGraphTypeSystem;

impl GraphTypeSystem for PlaceholderGraphTypeSystem {
    type Type = PlaceholderGraphType;

    const ID: &'static str = "__placeholder";

    fn can_convert(_from: Self::Type, _to: Self::Type) -> Option<super::ConversionResult> { None }
}

fn erased_color<T: GraphType>(value: &dyn Any) -> Color {
    let port = value
        .downcast_ref::<PortType<T>>()
        .expect("port erasure type mismatch");
    match &port.constraint {
        TypeConstraint::Any => Color::WHITE,
        TypeConstraint::Exact(ty) => ty.color(),
        TypeConstraint::AnyOf(set) => set.iter().next().map_or(Color::WHITE, GraphType::color),
        TypeConstraint::Category(_) => port
            .candidates()
            .iter()
            .next()
            .map_or(Color::WHITE, GraphType::color),
    }
}

fn erased_label<T: GraphType>(value: &dyn Any) -> String {
    let port = value
        .downcast_ref::<PortType<T>>()
        .expect("port erasure type mismatch");
    let label = match &port.constraint {
        TypeConstraint::Any => "any".to_owned(),
        TypeConstraint::Exact(ty) => ty.to_string(),
        TypeConstraint::AnyOf(set) => format!("any of {}", set.len()),
        TypeConstraint::Category(category) => category.to_string(),
    };
    if port.array {
        format!("[{label}]")
    } else {
        label
    }
}

fn erased_literal<T: GraphType>(value: &dyn Any) -> bool {
    let port = value
        .downcast_ref::<PortType<T>>()
        .expect("port erasure type mismatch");
    !port.array && matches!(&port.constraint, TypeConstraint::Exact(ty) if ty.is_literal())
}

#[cfg(test)]
mod tests {
    use super::Category;

    #[test]
    fn category_contains_itself_and_descendants_only() {
        let math = Category::new("Math");
        assert!(math.contains(&Category::new("Math")));
        assert!(math.contains(&Category::new("Math/Vector")));
        assert!(!math.contains(&Category::new("Maths")));
        assert!(!math.contains(&Category::new("Asset/Math")));
    }
}
