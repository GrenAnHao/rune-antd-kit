//! Core Blockly AST, typed connection graph, shadow blocks, mutators, JSON serialization,
//! undo/redo history, trashcan stack, and clean-up layout.

use std::collections::{BTreeMap, BTreeSet};

use antd_tokens::types::hex;
use rune::Color;
use serde::{Deserialize, Serialize};

/// Maximum number of deleted subtrees retained in [`BlockWorkspace::trash`].
pub const MAX_TRASH_ENTRIES: usize = 20;

/// Maximum dynamic item count allowed on `lists_create_with` and `text_join`.
pub const MAX_MUTATOR_ITEMS: usize = 16;

/// Canonical `parent_slot` marker for `next` statement links.
const SLOT_NEXT: &str = "NEXT";

/// The 9 classic Blockly toolbox categories and palette colors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BlockCategory {
    #[default]
    Events,
    Logic,
    Loops,
    Math,
    Text,
    Lists,
    Variables,
    Functions,
    Hardware,
}

impl BlockCategory {
    /// All 9 categories in canonical toolbox display order.
    pub const ALL: [Self; 9] = [
        Self::Events,
        Self::Logic,
        Self::Loops,
        Self::Math,
        Self::Text,
        Self::Lists,
        Self::Variables,
        Self::Functions,
        Self::Hardware,
    ];

    /// Stable ASCII identifier used in keys and accessibility IDs.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Events => "events",
            Self::Logic => "logic",
            Self::Loops => "loops",
            Self::Math => "math",
            Self::Text => "text",
            Self::Lists => "lists",
            Self::Variables => "variables",
            Self::Functions => "functions",
            Self::Hardware => "hardware",
        }
    }

    /// Classic Blockly RGB color integer (`0xRRGGBB`).
    pub const fn hex_rgb(self) -> u32 {
        match self {
            Self::Events => 0xFFAB19,
            Self::Logic => 0x5B80A5,
            Self::Loops => 0x5BA55B,
            Self::Math => 0x5B67A5,
            Self::Text => 0x5BA58C,
            Self::Lists => 0x745BA5,
            Self::Variables => 0xA55B80,
            Self::Functions => 0x995BA5,
            Self::Hardware => 0x00A4A6,
        }
    }

    /// Linear-sRGB color token derived from [`Self::hex_rgb`].
    pub fn color(self) -> Color {
        hex(self.hex_rgb())
    }

    /// Localized display label (`en-US` / `zh-CN`).
    pub const fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::Events, true) => "事件",
            (Self::Events, false) => "Events",
            (Self::Logic, true) => "逻辑",
            (Self::Logic, false) => "Logic",
            (Self::Loops, true) => "循环",
            (Self::Loops, false) => "Loops",
            (Self::Math, true) => "数学",
            (Self::Math, false) => "Math",
            (Self::Text, true) => "文本",
            (Self::Text, false) => "Text",
            (Self::Lists, true) => "列表",
            (Self::Lists, false) => "Lists",
            (Self::Variables, true) => "变量",
            (Self::Variables, false) => "Variables",
            (Self::Functions, true) => "函数",
            (Self::Functions, false) => "Functions",
            (Self::Hardware, true) => "硬件 / IoT",
            (Self::Hardware, false) => "Hardware / IoT",
        }
    }
}

/// Static type check tags for Blockly value inputs and outputs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ValueCheck {
    #[default]
    Any,
    Number,
    String,
    Boolean,
    List,
    Colour,
}

impl ValueCheck {
    /// Returns `true` if a block outputting `self` may plug into an input expecting `expected`.
    pub const fn is_compatible_with(self, expected: ValueCheck) -> bool {
        matches!((self, expected), (_, ValueCheck::Any) | (ValueCheck::Any, _))
            || matches!(
                (self, expected),
                (ValueCheck::Number, ValueCheck::Number)
                    | (ValueCheck::String, ValueCheck::String)
                    | (ValueCheck::Boolean, ValueCheck::Boolean)
                    | (ValueCheck::List, ValueCheck::List)
                    | (ValueCheck::Colour, ValueCheck::Colour)
            )
    }
}

/// Silhouette shape category of a Blockly block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlockShapeKind {
    Hat,
    #[default]
    Statement,
    Terminal,
    Value,
    Boolean,
}

/// Connection descriptor declared by a [`BlockDefinition`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionKind {
    PreviousStatement,
    NextStatement,
    OutputValue(ValueCheck),
    InputValue {
        name: String,
        check: ValueCheck,
        shadow_kind: Option<String>,
        shadow_default: Option<String>,
    },
    InputStatement {
        name: String,
    },
}

/// Inline editable or static field contained inside a block row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum BlockField {
    Label {
        text: String,
        text_zh: String,
    },
    NumberInput {
        name: String,
        value: f64,
        min: Option<f64>,
        max: Option<f64>,
        step: Option<f64>,
    },
    TextInput {
        name: String,
        value: String,
    },
    Dropdown {
        name: String,
        value: String,
        options: Vec<(String, String)>,
    },
    Checkbox {
        name: String,
        checked: bool,
    },
    Colour {
        name: String,
        hex: String,
    },
    Variable {
        name: String,
        var_name: String,
    },
}

impl BlockField {
    /// Returns the field's stable identifier, or `None` for static [`Self::Label`] fields.
    pub fn field_name(&self) -> Option<&str> {
        match self {
            Self::Label { .. } => None,
            Self::NumberInput { name, .. }
            | Self::TextInput { name, .. }
            | Self::Dropdown { name, .. }
            | Self::Checkbox { name, .. }
            | Self::Colour { name, .. }
            | Self::Variable { name, .. } => Some(name.as_str()),
        }
    }

    /// Returns the localized display string rendered inside the block row or capsule.
    pub fn display_text(&self, is_zh: bool) -> String {
        match self {
            Self::Label { text, text_zh } => {
                if is_zh && !text_zh.is_empty() {
                    text_zh.clone()
                } else {
                    text.clone()
                }
            }
            Self::NumberInput { value, .. } => format_num(*value),
            Self::TextInput { value, .. } => value.clone(),
            Self::Dropdown { value, options, .. } => options
                .iter()
                .find(|(id, _)| id == value)
                .map(|(_, label)| label.clone())
                .unwrap_or_else(|| value.clone()),
            Self::Checkbox { checked, .. } => {
                if *checked { "✓".to_owned() } else { "☐".to_owned() }
            }
            Self::Colour { hex, .. } => hex.clone(),
            Self::Variable { var_name, .. } => var_name.clone(),
        }
    }

    /// Returns the canonical serialized string representation of an editable field value.
    pub fn value_as_string(&self) -> String {
        match self {
            Self::Label { text, .. } => text.clone(),
            Self::NumberInput { value, .. } => format_num(*value),
            Self::TextInput { value, .. } => value.clone(),
            Self::Dropdown { value, .. } => value.clone(),
            Self::Checkbox { checked, .. } => checked.to_string(),
            Self::Colour { hex, .. } => hex.clone(),
            Self::Variable { var_name, .. } => var_name.clone(),
        }
    }
}

fn format_num(v: f64) -> String {
    if v.is_finite() && (v - v.round()).abs() < 1e-9 && v.abs() < 1e12 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v}")
    }
}

/// Element inside an inline block row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowSegment {
    Field(usize),
    ValueInput(String),
}

/// Structural row layout emitted by a [`BlockDefinition`] or dynamic mutator.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockRowSpec {
    Inline {
        segments: Vec<RowSegment>,
    },
    StatementMouth {
        name: String,
        label: String,
        label_zh: String,
    },
}

/// Mutator configuration attached to extensible blocks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MutatorState {
    #[default]
    None,
    IfMutator {
        else_if_count: usize,
        has_else: bool,
    },
    ListCreateMutator {
        item_count: usize,
    },
    TextJoinMutator {
        item_count: usize,
    },
    ProcedureMutator {
        params: Vec<String>,
    },
}

impl MutatorState {
    /// Returns `true` when this block exposes interactive mutator `+/-` controls.
    pub const fn is_mutable(&self) -> bool {
        !matches!(self, Self::None)
    }
}

/// Structural edit applied to a mutable block's [`MutatorState`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MutatorAction {
    AddElseIf,
    RemoveElseIf,
    ToggleElse,
    AddItem,
    RemoveItem,
    AddParam(String),
    RemoveParam,
}

/// Immutable schema definition for one Blockly block kind.
#[derive(Clone, Debug)]
pub struct BlockDefinition {
    pub kind: String,
    pub category: BlockCategory,
    pub shape: BlockShapeKind,
    pub label: String,
    pub label_zh: String,
    pub tooltip: String,
    pub tooltip_zh: String,
    pub has_previous: bool,
    pub has_next: bool,
    pub output_check: Option<ValueCheck>,
    pub default_fields: Vec<BlockField>,
    pub connections: Vec<ConnectionKind>,
    pub rows: Vec<BlockRowSpec>,
    pub default_mutator: MutatorState,
}

/// Live block instance stored in [`BlockWorkspace`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockInstance {
    pub id: String,
    pub kind: String,
    pub category: BlockCategory,
    pub shape: BlockShapeKind,
    pub x: f32,
    pub y: f32,
    pub is_shadow: bool,
    pub collapsed: bool,
    pub disabled: bool,
    pub fields: Vec<BlockField>,
    pub mutator: MutatorState,
    pub value_inputs: BTreeMap<String, String>,
    pub shadow_inputs: BTreeMap<String, String>,
    pub statement_inputs: BTreeMap<String, String>,
    pub next: Option<String>,
    pub parent: Option<String>,
    pub parent_slot: Option<String>,
}

/// Variable record in Blockly v10+ JSON serialization.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlocklyVariableDef {
    pub id: String,
    pub name: String,
}

/// Connection wrapper in Blockly v10+ JSON serialization.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlocklyJsonConnection {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block: Option<BlocklyJsonNode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<BlocklyJsonNode>,
}

/// Input entry inside [`BlocklyJsonNode`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BlocklyJsonInput(pub BlocklyJsonConnection);

/// Recursive serialized block node aligned with Blockly v10+ JSON format.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlocklyJsonNode {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<f32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub collapsed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: BTreeMap<String, BlocklyJsonConnection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<Box<BlocklyJsonConnection>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra_state: Option<MutatorState>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Top-level `blocks` section of Blockly v10+ JSON.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlocklyJsonBlocksSection {
    pub language_version: u32,
    pub blocks: Vec<BlocklyJsonNode>,
}

/// Complete Blockly v10+ workspace JSON document.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlocklyJsonDocument {
    pub blocks: BlocklyJsonBlocksSection,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<BlocklyVariableDef>,
}

/// Deleted block subtree stored in the workspace trashcan stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeletedSubtree {
    pub root_id: String,
    pub root_kind: String,
    pub root_category: BlockCategory,
    pub blocks: Vec<BlockInstance>,
}

/// Authentic Blockly rendering styles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlocklyRendererStyle {
    #[default]
    Zelos,
    Geras,
    Thrasos,
}

impl BlocklyRendererStyle {
    pub const ALL: [Self; 3] = [Self::Zelos, Self::Geras, Self::Thrasos];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Zelos => "Zelos",
            Self::Geras => "Geras",
            Self::Thrasos => "Thrasos",
        }
    }
}

/// Supported live code generation targets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CodeTarget {
    #[default]
    Python,
    JavaScript,
    Rust,
    Lua,
}

impl CodeTarget {
    pub const ALL: [Self; 4] = [Self::Python, Self::JavaScript, Self::Rust, Self::Lua];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Python => "Python",
            Self::JavaScript => "JavaScript",
            Self::Rust => "Rust",
            Self::Lua => "Lua",
        }
    }

    pub const fn ext(self) -> &'static str {
        match self {
            Self::Python => "py",
            Self::JavaScript => "js",
            Self::Rust => "rs",
            Self::Lua => "lua",
        }
    }
}

/// Flagship demo presets bundled with `BlocklyWorkspace`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlocklyPreset {
    #[default]
    SmartTempController,
    FibonacciAlgorithm,
    FunctionPipeline,
    InteractivePlayground,
    EmptyWorkspace,
}

impl BlocklyPreset {
    pub const ALL: [Self; 5] = [
        Self::SmartTempController,
        Self::FibonacciAlgorithm,
        Self::FunctionPipeline,
        Self::InteractivePlayground,
        Self::EmptyWorkspace,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::SmartTempController => "smart-temp",
            Self::FibonacciAlgorithm => "fibonacci",
            Self::FunctionPipeline => "function-pipeline",
            Self::InteractivePlayground => "playground",
            Self::EmptyWorkspace => "empty",
        }
    }

    pub const fn title(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::SmartTempController, true) => "智能温控 IoT",
            (Self::SmartTempController, false) => "Smart Temp IoT",
            (Self::FibonacciAlgorithm, true) => "斐波那契算法",
            (Self::FibonacciAlgorithm, false) => "Fibonacci",
            (Self::FunctionPipeline, true) => "函数管道",
            (Self::FunctionPipeline, false) => "Function Pipeline",
            (Self::InteractivePlayground, true) => "自由演练场",
            (Self::InteractivePlayground, false) => "Playground",
            (Self::EmptyWorkspace, true) => "空白画布",
            (Self::EmptyWorkspace, false) => "Empty",
        }
    }

    pub const fn subtitle(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::SmartTempController, true) => "传感器 · GPIO/PWM · Telemetry",
            (Self::SmartTempController, false) => "Sensors · GPIO/PWM · Telemetry",
            (Self::FibonacciAlgorithm, true) => "循环 · 变量 · 列表输出",
            (Self::FibonacciAlgorithm, false) => "Loops · Variables · Lists",
            (Self::FunctionPipeline, true) => "自定义函数 · 传参 · 返回值",
            (Self::FunctionPipeline, false) => "Procedures · Params · Return",
            (Self::InteractivePlayground, true) => "嵌套表达式 · Mutator · 影子积木",
            (Self::InteractivePlayground, false) => "Nested Expr · Mutator · Shadows",
            (Self::EmptyWorkspace, true) => "从工具箱拖入积木开始",
            (Self::EmptyWorkspace, false) => "Drag blocks from Toolbox",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct WorkspaceSnapshot {
    blocks: BTreeMap<String, BlockInstance>,
    top_blocks: Vec<String>,
    variables: Vec<String>,
    next_seq: u64,
}

/// Complete mutable Blockly workspace AST with history, trashcan, and typed connections.
#[derive(Clone, Debug, Default)]
pub struct BlockWorkspace {
    pub blocks: BTreeMap<String, BlockInstance>,
    pub top_blocks: Vec<String>,
    pub variables: Vec<String>,
    pub trash: Vec<DeletedSubtree>,
    pub next_seq: u64,
    undo_stack: Vec<WorkspaceSnapshot>,
    redo_stack: Vec<WorkspaceSnapshot>,
}

impl BlockWorkspace {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn allocate_id(&mut self) -> String {
        loop {
            self.next_seq += 1;
            let candidate = format!("blk_{}", self.next_seq);
            if !self.blocks.contains_key(&candidate) {
                return candidate;
            }
        }
    }

    pub fn get(&self, id: &str) -> Option<&BlockInstance> {
        self.blocks.get(id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut BlockInstance> {
        self.blocks.get_mut(id)
    }

    pub fn definition(&self, id: &str) -> Option<&'static BlockDefinition> {
        self.blocks
            .get(id)
            .and_then(|b| super::presets::find_definition(&b.kind))
    }

    /// Returns `true` when `input_name` on `parent_id` currently holds a non-shadow block.
    pub fn is_connected_real_value(&self, parent_id: &str, input_name: &str) -> bool {
        self.blocks
            .get(parent_id)
            .and_then(|p| p.value_inputs.get(input_name))
            .and_then(|cid| self.blocks.get(cid))
            .is_some_and(|c| !c.is_shadow)
    }

    /// Returns the shadow block owned by `parent_id`'s `input_name` (active or tucked behind a real block).
    pub fn shadow_of_input(&self, parent_id: &str, input_name: &str) -> Option<&BlockInstance> {
        let sid = self.blocks.get(parent_id)?.shadow_inputs.get(input_name)?;
        self.blocks.get(sid)
    }

    /// Returns the dynamic row layout of `block`, expanding mutator inputs/mouths/params.
    pub fn effective_rows(&self, block: &BlockInstance) -> Vec<BlockRowSpec> {
        match &block.mutator {
            MutatorState::IfMutator {
                else_if_count,
                has_else,
            } => {
                let mut rows = Vec::with_capacity(2 + else_if_count * 2 + usize::from(*has_else));
                let mut first = Vec::with_capacity(3);
                if !block.fields.is_empty() {
                    first.push(RowSegment::Field(0));
                }
                first.push(RowSegment::ValueInput("IF0".to_owned()));
                if block.fields.len() > 1 {
                    first.push(RowSegment::Field(1));
                }
                rows.push(BlockRowSpec::Inline { segments: first });
                rows.push(BlockRowSpec::StatementMouth {
                    name: "DO0".to_owned(),
                    label: "do".to_owned(),
                    label_zh: "执行".to_owned(),
                });
                for i in 1..=*else_if_count {
                    let mut cond = Vec::with_capacity(3);
                    if block.fields.len() > 2 {
                        cond.push(RowSegment::Field(2));
                    }
                    cond.push(RowSegment::ValueInput(format!("IF{i}")));
                    if block.fields.len() > 1 {
                        cond.push(RowSegment::Field(1));
                    }
                    rows.push(BlockRowSpec::Inline { segments: cond });
                    rows.push(BlockRowSpec::StatementMouth {
                        name: format!("DO{i}"),
                        label: "do".to_owned(),
                        label_zh: "执行".to_owned(),
                    });
                }
                if *has_else {
                    rows.push(BlockRowSpec::StatementMouth {
                        name: "ELSE".to_owned(),
                        label: "else".to_owned(),
                        label_zh: "否则".to_owned(),
                    });
                }
                rows
            }
            MutatorState::ListCreateMutator { item_count }
            | MutatorState::TextJoinMutator { item_count } => {
                let count = (*item_count).min(MAX_MUTATOR_ITEMS);
                build_chunked_item_rows(block, count)
            }
            MutatorState::ProcedureMutator { params } => match block.kind.as_str() {
                "procedures_defnoreturn" => {
                    let mut head = Vec::new();
                    if !block.fields.is_empty() {
                        head.push(RowSegment::Field(0));
                    }
                    if block.fields.len() > 1 {
                        head.push(RowSegment::Field(1));
                    }
                    if !params.is_empty() {
                        if block.fields.len() > 2 {
                            head.push(RowSegment::Field(2));
                        }
                        for i in 0..params.len() {
                            let fi = 3 + i;
                            if fi < block.fields.len() {
                                head.push(RowSegment::Field(fi));
                            }
                        }
                    }
                    vec![
                        BlockRowSpec::Inline { segments: head },
                        BlockRowSpec::StatementMouth {
                            name: "STACK".to_owned(),
                            label: "do".to_owned(),
                            label_zh: "执行".to_owned(),
                        },
                    ]
                }
                "procedures_defreturn" => {
                    let mut head = Vec::new();
                    if !block.fields.is_empty() {
                        head.push(RowSegment::Field(0));
                    }
                    if block.fields.len() > 1 {
                        head.push(RowSegment::Field(1));
                    }
                    if !params.is_empty() {
                        if block.fields.len() > 3 {
                            head.push(RowSegment::Field(3));
                        }
                        for i in 0..params.len() {
                            let fi = 4 + i;
                            if fi < block.fields.len() {
                                head.push(RowSegment::Field(fi));
                            }
                        }
                    }
                    let mut ret_row = Vec::with_capacity(2);
                    if block.fields.len() > 2 {
                        ret_row.push(RowSegment::Field(2));
                    }
                    ret_row.push(RowSegment::ValueInput("RETURN".to_owned()));
                    vec![
                        BlockRowSpec::Inline { segments: head },
                        BlockRowSpec::StatementMouth {
                            name: "STACK".to_owned(),
                            label: "do".to_owned(),
                            label_zh: "执行".to_owned(),
                        },
                        BlockRowSpec::Inline { segments: ret_row },
                    ]
                }
                "procedures_callnoreturn" | "procedures_callreturn" => {
                    let mut head = Vec::new();
                    if !block.fields.is_empty() {
                        head.push(RowSegment::Field(0));
                    }
                    if block.fields.len() > 1 {
                        head.push(RowSegment::Field(1));
                    }
                    for i in 0..params.len() {
                        let fi = 2 + i;
                        if fi < block.fields.len() {
                            head.push(RowSegment::Field(fi));
                        }
                        head.push(RowSegment::ValueInput(format!("ARG{i}")));
                    }
                    vec![BlockRowSpec::Inline { segments: head }]
                }
                _ => super::presets::find_definition(&block.kind)
                    .map(|d| d.rows.clone())
                    .unwrap_or_default(),
            },
            MutatorState::None => super::presets::find_definition(&block.kind)
                .map(|d| d.rows.clone())
                .unwrap_or_default(),
        }
    }

    /// Resolves the accepted [`ValueCheck`] for static or dynamic mutator value inputs.
    pub fn effective_input_check(&self, block: &BlockInstance, input_name: &str) -> ValueCheck {
        if let Some(def) = super::presets::find_definition(&block.kind) {
            for conn in &def.connections {
                if let ConnectionKind::InputValue { name, check, .. } = conn
                    && name == input_name
                {
                    return *check;
                }
            }
        }
        match &block.mutator {
            MutatorState::IfMutator { else_if_count, .. } => {
                if let Some(idx) = parse_indexed_slot(input_name, "IF")
                    && idx <= *else_if_count
                {
                    return ValueCheck::Boolean;
                }
            }
            MutatorState::ListCreateMutator { item_count }
            | MutatorState::TextJoinMutator { item_count } => {
                if let Some(idx) = parse_indexed_slot(input_name, "ADD")
                    && idx < (*item_count).min(MAX_MUTATOR_ITEMS)
                {
                    return ValueCheck::Any;
                }
            }
            MutatorState::ProcedureMutator { params } => {
                if matches!(
                    block.kind.as_str(),
                    "procedures_callnoreturn" | "procedures_callreturn"
                ) && let Some(idx) = parse_indexed_slot(input_name, "ARG")
                    && idx < params.len()
                {
                    return ValueCheck::Any;
                }
            }
            MutatorState::None => {}
        }
        ValueCheck::Any
    }

    pub fn create_block(&mut self, kind: &str, x: f32, y: f32) -> Option<String> {
        let id = self.allocate_id();
        self.create_block_with_id(&id, kind, x, y).then_some(id)
    }

    pub fn create_block_with_id(&mut self, id: &str, kind: &str, x: f32, y: f32) -> bool {
        if self.blocks.contains_key(id) {
            return false;
        }
        let Some(def) = super::presets::find_definition(kind) else {
            return false;
        };
        self.bump_seq_for_id(id);
        let inst = BlockInstance {
            id: id.to_owned(),
            kind: def.kind.clone(),
            category: def.category,
            shape: def.shape,
            x,
            y,
            is_shadow: false,
            collapsed: false,
            disabled: false,
            fields: def.default_fields.clone(),
            mutator: def.default_mutator.clone(),
            value_inputs: BTreeMap::new(),
            shadow_inputs: BTreeMap::new(),
            statement_inputs: BTreeMap::new(),
            next: None,
            parent: None,
            parent_slot: None,
        };
        self.blocks.insert(id.to_owned(), inst);
        self.top_blocks.push(id.to_owned());
        self.sync_procedure_param_fields(id);

        // Register default variable names declared on newly created blocks.
        if let Some(b) = self.blocks.get(id) {
            let vars: Vec<String> = b
                .fields
                .iter()
                .filter_map(|f| match f {
                    BlockField::Variable { var_name, .. } => Some(var_name.clone()),
                    _ => None,
                })
                .collect();
            for v in vars {
                self.ensure_variable(&v);
            }
        }

        // Auto-spawn authentic shadow blocks for value inputs declaring `shadow_kind`.
        let shadow_specs: Vec<(String, String, Option<String>)> = def
            .connections
            .iter()
            .filter_map(|c| match c {
                ConnectionKind::InputValue {
                    name,
                    shadow_kind: Some(sk),
                    shadow_default,
                    ..
                } => Some((name.clone(), sk.clone(), shadow_default.clone())),
                _ => None,
            })
            .collect();
        for (input_name, shadow_kind, shadow_default) in shadow_specs {
            self.spawn_shadow_block(id, &input_name, &shadow_kind, shadow_default.as_deref());
        }
        true
    }

    fn spawn_shadow_block(
        &mut self,
        owner_id: &str,
        input_name: &str,
        shadow_kind: &str,
        shadow_default: Option<&str>,
    ) -> Option<String> {
        let def = super::presets::find_definition(shadow_kind)?;
        let preferred = format!("{owner_id}_sh_{input_name}");
        let shadow_id = if self.blocks.contains_key(&preferred) {
            self.allocate_id()
        } else {
            preferred
        };
        let mut fields = def.default_fields.clone();
        if let Some(raw_default) = shadow_default {
            apply_shadow_default(&mut fields, raw_default);
        }
        let shadow = BlockInstance {
            id: shadow_id.clone(),
            kind: def.kind.clone(),
            category: def.category,
            shape: def.shape,
            x: 0.0,
            y: 0.0,
            is_shadow: true,
            collapsed: false,
            disabled: false,
            fields,
            mutator: def.default_mutator.clone(),
            value_inputs: BTreeMap::new(),
            shadow_inputs: BTreeMap::new(),
            statement_inputs: BTreeMap::new(),
            next: None,
            parent: Some(owner_id.to_owned()),
            parent_slot: Some(input_name.to_owned()),
        };
        self.blocks.insert(shadow_id.clone(), shadow);
        if let Some(owner) = self.blocks.get_mut(owner_id) {
            owner
                .shadow_inputs
                .insert(input_name.to_owned(), shadow_id.clone());
            owner
                .value_inputs
                .insert(input_name.to_owned(), shadow_id.clone());
        }
        Some(shadow_id)
    }

    fn has_value_input(&self, block: &BlockInstance, input_name: &str) -> bool {
        self.effective_rows(block).into_iter().any(|row| {
            matches!(row, BlockRowSpec::Inline { segments } if segments.iter().any(|seg| {
                matches!(seg, RowSegment::ValueInput(n) if n == input_name)
            }))
        })
    }

    fn has_statement_mouth(&self, block: &BlockInstance, mouth_name: &str) -> bool {
        self.effective_rows(block).into_iter().any(|row| {
            matches!(row, BlockRowSpec::StatementMouth { name, .. } if name == mouth_name)
        })
    }

    pub fn can_connect_value(&self, parent_id: &str, input_name: &str, child_id: &str) -> bool {
        if parent_id == child_id {
            return false;
        }
        let (Some(parent), Some(child)) = (self.blocks.get(parent_id), self.blocks.get(child_id))
        else {
            return false;
        };
        if parent.is_shadow || child.is_shadow {
            return false;
        }
        if self.is_descendant(child_id, parent_id) {
            return false;
        }
        if !self.has_value_input(parent, input_name) {
            return false;
        }
        let Some(child_def) = super::presets::find_definition(&child.kind) else {
            return false;
        };
        let Some(output_check) = child_def.output_check else {
            return false;
        };
        let expected = self.effective_input_check(parent, input_name);
        output_check.is_compatible_with(expected)
    }

    pub fn can_connect_next(&self, prev_id: &str, next_id: &str) -> bool {
        if prev_id == next_id {
            return false;
        }
        let (Some(prev), Some(next)) = (self.blocks.get(prev_id), self.blocks.get(next_id)) else {
            return false;
        };
        if prev.is_shadow || next.is_shadow {
            return false;
        }
        if self.is_descendant(next_id, prev_id) {
            return false;
        }
        let (Some(prev_def), Some(next_def)) = (
            super::presets::find_definition(&prev.kind),
            super::presets::find_definition(&next.kind),
        ) else {
            return false;
        };
        if !prev_def.has_next || !next_def.has_previous {
            return false;
        }
        if prev.next.is_some() {
            let tail_id = self.chain_tail_id(next_id);
            if let Some(tail_def) = self
                .blocks
                .get(&tail_id)
                .and_then(|t| super::presets::find_definition(&t.kind))
                && !tail_def.has_next
            {
                return false;
            }
        }
        true
    }

    pub fn can_connect_statement(
        &self,
        parent_id: &str,
        mouth_name: &str,
        child_id: &str,
    ) -> bool {
        if parent_id == child_id {
            return false;
        }
        let (Some(parent), Some(child)) = (self.blocks.get(parent_id), self.blocks.get(child_id))
        else {
            return false;
        };
        if parent.is_shadow || child.is_shadow {
            return false;
        }
        if self.is_descendant(child_id, parent_id) {
            return false;
        }
        if !self.has_statement_mouth(parent, mouth_name) {
            return false;
        }
        let Some(child_def) = super::presets::find_definition(&child.kind) else {
            return false;
        };
        if !child_def.has_previous {
            return false;
        }
        if parent.statement_inputs.contains_key(mouth_name) {
            let tail_id = self.chain_tail_id(child_id);
            if let Some(tail_def) = self
                .blocks
                .get(&tail_id)
                .and_then(|t| super::presets::find_definition(&t.kind))
                && !tail_def.has_next
            {
                return false;
            }
        }
        true
    }

    pub fn connect_value(&mut self, parent_id: &str, input_name: &str, child_id: &str) -> bool {
        if !self.can_connect_value(parent_id, input_name, child_id) {
            return false;
        }
        self.detach_if_attached(child_id);
        self.top_blocks.retain(|t| t != child_id);

        // Tuck existing shadow or kick out any previously plugged real block.
        let existing = self
            .blocks
            .get(parent_id)
            .and_then(|p| p.value_inputs.get(input_name).cloned());
        if let Some(existing_id) = existing
            && existing_id != child_id
        {
            let is_existing_shadow = self
                .blocks
                .get(&existing_id)
                .is_some_and(|b| b.is_shadow);
            if is_existing_shadow {
                if let Some(sh) = self.blocks.get_mut(&existing_id) {
                    sh.parent = None;
                    sh.parent_slot = None;
                }
            } else {
                let (px, py) = self
                    .blocks
                    .get(parent_id)
                    .map(|p| (p.x + 28.0, p.y + 28.0))
                    .unwrap_or((28.0, 28.0));
                if let Some(old) = self.blocks.get_mut(&existing_id) {
                    old.parent = None;
                    old.parent_slot = None;
                    old.x = px;
                    old.y = py;
                }
                if !self.top_blocks.iter().any(|t| t == &existing_id) {
                    self.top_blocks.push(existing_id);
                }
            }
        }

        // Ensure any saved shadow stays tucked with parent = None while the real block occupies the slot.
        if let Some(saved_sh_id) = self
            .blocks
            .get(parent_id)
            .and_then(|p| p.shadow_inputs.get(input_name).cloned())
            && let Some(sh) = self.blocks.get_mut(&saved_sh_id)
        {
            sh.parent = None;
            sh.parent_slot = None;
        }

        if let Some(parent) = self.blocks.get_mut(parent_id) {
            parent
                .value_inputs
                .insert(input_name.to_owned(), child_id.to_owned());
        }
        if let Some(child) = self.blocks.get_mut(child_id) {
            child.parent = Some(parent_id.to_owned());
            child.parent_slot = Some(input_name.to_owned());
        }
        true
    }

    pub fn connect_next(&mut self, prev_id: &str, next_id: &str) -> bool {
        if !self.can_connect_next(prev_id, next_id) {
            return false;
        }
        self.detach_if_attached(next_id);
        self.top_blocks.retain(|t| t != next_id);

        let displaced = self.blocks.get(prev_id).and_then(|p| p.next.clone());
        let tail_id = self.chain_tail_id(next_id);

        if let Some(prev) = self.blocks.get_mut(prev_id) {
            prev.next = Some(next_id.to_owned());
        }
        if let Some(next) = self.blocks.get_mut(next_id) {
            next.parent = Some(prev_id.to_owned());
            next.parent_slot = Some(SLOT_NEXT.to_owned());
        }
        if let Some(old_next_id) = displaced
            && old_next_id != next_id
            && old_next_id != tail_id
        {
            if let Some(tail) = self.blocks.get_mut(&tail_id) {
                tail.next = Some(old_next_id.clone());
            }
            if let Some(old_next) = self.blocks.get_mut(&old_next_id) {
                old_next.parent = Some(tail_id);
                old_next.parent_slot = Some(SLOT_NEXT.to_owned());
            }
            self.top_blocks.retain(|t| t != &old_next_id);
        }
        true
    }

    pub fn connect_statement(
        &mut self,
        parent_id: &str,
        mouth_name: &str,
        child_id: &str,
    ) -> bool {
        if !self.can_connect_statement(parent_id, mouth_name, child_id) {
            return false;
        }
        self.detach_if_attached(child_id);
        self.top_blocks.retain(|t| t != child_id);

        let displaced = self
            .blocks
            .get(parent_id)
            .and_then(|p| p.statement_inputs.get(mouth_name).cloned());
        let tail_id = self.chain_tail_id(child_id);

        if let Some(parent) = self.blocks.get_mut(parent_id) {
            parent
                .statement_inputs
                .insert(mouth_name.to_owned(), child_id.to_owned());
        }
        if let Some(child) = self.blocks.get_mut(child_id) {
            child.parent = Some(parent_id.to_owned());
            child.parent_slot = Some(mouth_name.to_owned());
        }
        if let Some(old_first_id) = displaced
            && old_first_id != child_id
            && old_first_id != tail_id
        {
            if let Some(tail) = self.blocks.get_mut(&tail_id) {
                tail.next = Some(old_first_id.clone());
            }
            if let Some(old_first) = self.blocks.get_mut(&old_first_id) {
                old_first.parent = Some(tail_id);
                old_first.parent_slot = Some(SLOT_NEXT.to_owned());
            }
            self.top_blocks.retain(|t| t != &old_first_id);
        }
        true
    }

    pub fn detach_block(&mut self, id: &str) -> bool {
        let Some(block) = self.blocks.get(id) else {
            return false;
        };
        if block.is_shadow {
            return false;
        }
        let Some(parent_id) = block.parent.clone() else {
            return false;
        };
        let parent_slot = block.parent_slot.clone();
        let (parent_x, parent_y) = self
            .blocks
            .get(&parent_id)
            .map(|p| (p.x, p.y))
            .unwrap_or((block.x, block.y));

        self.unlink_from_parent(&parent_id, parent_slot.as_deref(), id, true);

        if let Some(b) = self.blocks.get_mut(id) {
            b.parent = None;
            b.parent_slot = None;
            if (b.x - 0.0).abs() < 1e-4 && (b.y - 0.0).abs() < 1e-4 {
                b.x = parent_x + 24.0;
                b.y = parent_y + 24.0;
            }
        }
        if !self.top_blocks.iter().any(|t| t == id) {
            self.top_blocks.push(id.to_owned());
        }
        true
    }

    fn detach_if_attached(&mut self, id: &str) {
        let info = self
            .blocks
            .get(id)
            .and_then(|b| b.parent.clone().map(|p| (p, b.parent_slot.clone())));
        if let Some((parent_id, slot)) = info {
            self.unlink_from_parent(&parent_id, slot.as_deref(), id, true);
            if let Some(b) = self.blocks.get_mut(id) {
                b.parent = None;
                b.parent_slot = None;
            }
        }
    }

    fn unlink_from_parent(
        &mut self,
        parent_id: &str,
        hint_slot: Option<&str>,
        child_id: &str,
        restore_shadow: bool,
    ) {
        let mut restored_shadow: Option<(String, String)> = None;
        if let Some(parent) = self.blocks.get_mut(parent_id) {
            if hint_slot == Some(SLOT_NEXT) || parent.next.as_deref() == Some(child_id) {
                if parent.next.as_deref() == Some(child_id) {
                    parent.next = None;
                }
            } else if let Some(slot) = hint_slot {
                if parent.statement_inputs.get(slot).map(String::as_str) == Some(child_id) {
                    parent.statement_inputs.remove(slot);
                } else if parent.value_inputs.get(slot).map(String::as_str) == Some(child_id) {
                    parent.value_inputs.remove(slot);
                    if restore_shadow
                        && let Some(sh_id) = parent.shadow_inputs.get(slot).cloned()
                    {
                        parent.value_inputs.insert(slot.to_owned(), sh_id.clone());
                        restored_shadow = Some((slot.to_owned(), sh_id));
                    }
                }
            } else {
                // Fallback scan when `parent_slot` was omitted.
                if let Some(slot) = parent
                    .statement_inputs
                    .iter()
                    .find(|(_, v)| v.as_str() == child_id)
                    .map(|(k, _)| k.clone())
                {
                    parent.statement_inputs.remove(&slot);
                } else if let Some(slot) = parent
                    .value_inputs
                    .iter()
                    .find(|(_, v)| v.as_str() == child_id)
                    .map(|(k, _)| k.clone())
                {
                    parent.value_inputs.remove(&slot);
                    if restore_shadow
                        && let Some(sh_id) = parent.shadow_inputs.get(&slot).cloned()
                    {
                        parent.value_inputs.insert(slot.clone(), sh_id.clone());
                        restored_shadow = Some((slot, sh_id));
                    }
                }
            }
        }
        if let Some((slot, sh_id)) = restored_shadow {
            if let Some(sh) = self.blocks.get_mut(&sh_id) {
                sh.parent = Some(parent_id.to_owned());
                sh.parent_slot = Some(slot);
            } else if let Some(parent) = self.blocks.get_mut(parent_id) {
                parent.value_inputs.remove(&slot);
                parent.shadow_inputs.remove(&slot);
            }
        }
    }

    pub fn bring_to_front(&mut self, id: &str) {
        if let Some(pos) = self.top_blocks.iter().position(|t| t == id) {
            let item = self.top_blocks.remove(pos);
            self.top_blocks.push(item);
        }
    }

    pub fn set_field_number(&mut self, id: &str, name: &str, val: f64) -> bool {
        let Some(b) = self.blocks.get_mut(id) else {
            return false;
        };
        for f in &mut b.fields {
            if let BlockField::NumberInput { name: n, value, .. } = f
                && n == name
            {
                *value = val;
                return true;
            }
        }
        false
    }

    pub fn set_field_text(&mut self, id: &str, name: &str, val: impl Into<String>) -> bool {
        let Some(b) = self.blocks.get_mut(id) else {
            return false;
        };
        for f in &mut b.fields {
            if let BlockField::TextInput { name: n, value } = f
                && n == name
            {
                *value = val.into();
                return true;
            }
        }
        false
    }

    pub fn set_field_dropdown(&mut self, id: &str, name: &str, val: impl Into<String>) -> bool {
        let Some(b) = self.blocks.get_mut(id) else {
            return false;
        };
        for f in &mut b.fields {
            if let BlockField::Dropdown { name: n, value, .. } = f
                && n == name
            {
                *value = val.into();
                return true;
            }
        }
        false
    }

    pub fn set_field_checkbox(&mut self, id: &str, name: &str, val: bool) -> bool {
        let Some(b) = self.blocks.get_mut(id) else {
            return false;
        };
        for f in &mut b.fields {
            if let BlockField::Checkbox { name: n, checked } = f
                && n == name
            {
                *checked = val;
                return true;
            }
        }
        false
    }

    pub fn set_field_colour(&mut self, id: &str, name: &str, val: impl Into<String>) -> bool {
        let Some(b) = self.blocks.get_mut(id) else {
            return false;
        };
        for f in &mut b.fields {
            if let BlockField::Colour { name: n, hex } = f
                && n == name
            {
                *hex = val.into();
                return true;
            }
        }
        false
    }

    pub fn set_field_variable(&mut self, id: &str, name: &str, val: impl Into<String>) -> bool {
        let var = val.into();
        self.ensure_variable(&var);
        let Some(b) = self.blocks.get_mut(id) else {
            return false;
        };
        for f in &mut b.fields {
            if let BlockField::Variable { name: n, var_name } = f
                && n == name
            {
                *var_name = var;
                return true;
            }
        }
        false
    }

    pub fn mutate_block(&mut self, id: &str, action: MutatorAction) -> bool {
        let Some(current) = self.blocks.get(id).map(|b| b.mutator.clone()) else {
            return false;
        };
        match (current, action) {
            (
                MutatorState::IfMutator {
                    else_if_count,
                    has_else,
                },
                MutatorAction::AddElseIf,
            ) => {
                if let Some(b) = self.blocks.get_mut(id) {
                    b.mutator = MutatorState::IfMutator {
                        else_if_count: else_if_count + 1,
                        has_else,
                    };
                    return true;
                }
                false
            }
            (
                MutatorState::IfMutator {
                    else_if_count,
                    has_else,
                },
                MutatorAction::RemoveElseIf,
            ) => {
                if else_if_count == 0 {
                    return false;
                }
                let cond_slot = format!("IF{else_if_count}");
                let do_slot = format!("DO{else_if_count}");
                self.release_value_slot(id, &cond_slot);
                self.release_statement_slot(id, &do_slot);
                if let Some(b) = self.blocks.get_mut(id) {
                    b.mutator = MutatorState::IfMutator {
                        else_if_count: else_if_count - 1,
                        has_else,
                    };
                    return true;
                }
                false
            }
            (
                MutatorState::IfMutator {
                    else_if_count,
                    has_else,
                },
                MutatorAction::ToggleElse,
            ) => {
                if has_else {
                    self.release_statement_slot(id, "ELSE");
                }
                if let Some(b) = self.blocks.get_mut(id) {
                    b.mutator = MutatorState::IfMutator {
                        else_if_count,
                        has_else: !has_else,
                    };
                    return true;
                }
                false
            }
            (MutatorState::ListCreateMutator { item_count }, MutatorAction::AddItem) => {
                if item_count >= MAX_MUTATOR_ITEMS {
                    return false;
                }
                if let Some(b) = self.blocks.get_mut(id) {
                    b.mutator = MutatorState::ListCreateMutator {
                        item_count: item_count + 1,
                    };
                    return true;
                }
                false
            }
            (MutatorState::ListCreateMutator { item_count }, MutatorAction::RemoveItem) => {
                if item_count == 0 {
                    return false;
                }
                let slot = format!("ADD{}", item_count - 1);
                self.release_value_slot(id, &slot);
                if let Some(b) = self.blocks.get_mut(id) {
                    b.mutator = MutatorState::ListCreateMutator {
                        item_count: item_count - 1,
                    };
                    return true;
                }
                false
            }
            (MutatorState::TextJoinMutator { item_count }, MutatorAction::AddItem) => {
                if item_count >= MAX_MUTATOR_ITEMS {
                    return false;
                }
                if let Some(b) = self.blocks.get_mut(id) {
                    b.mutator = MutatorState::TextJoinMutator {
                        item_count: item_count + 1,
                    };
                    return true;
                }
                false
            }
            (MutatorState::TextJoinMutator { item_count }, MutatorAction::RemoveItem) => {
                if item_count == 0 {
                    return false;
                }
                let slot = format!("ADD{}", item_count - 1);
                self.release_value_slot(id, &slot);
                if let Some(b) = self.blocks.get_mut(id) {
                    b.mutator = MutatorState::TextJoinMutator {
                        item_count: item_count - 1,
                    };
                    return true;
                }
                false
            }
            (MutatorState::ProcedureMutator { mut params }, MutatorAction::AddParam(raw_name)) => {
                let param_name = {
                    let trimmed = raw_name.trim();
                    if trimmed.is_empty() {
                        format!("arg{}", params.len())
                    } else {
                        trimmed.to_owned()
                    }
                };
                if params.contains(&param_name) {
                    return false;
                }
                params.push(param_name);
                let proc_info = self.blocks.get(id).map(|b| (b.kind.clone(), procedure_name(b)));
                if let Some(b) = self.blocks.get_mut(id) {
                    b.mutator = MutatorState::ProcedureMutator {
                        params: params.clone(),
                    };
                }
                self.sync_procedure_param_fields(id);
                if let Some((kind, Some(pname))) = proc_info
                    && matches!(kind.as_str(), "procedures_defnoreturn" | "procedures_defreturn")
                {
                    self.sync_matching_callers(&pname, &params);
                }
                true
            }
            (MutatorState::ProcedureMutator { mut params }, MutatorAction::RemoveParam) => {
                if params.is_empty() {
                    return false;
                }
                let removed_idx = params.len() - 1;
                params.pop();
                let (kind, proc_name) = self
                    .blocks
                    .get(id)
                    .map(|b| (b.kind.clone(), procedure_name(b)))
                    .unwrap_or_default();
                if matches!(kind.as_str(), "procedures_callnoreturn" | "procedures_callreturn") {
                    let slot = format!("ARG{removed_idx}");
                    self.release_value_slot(id, &slot);
                }
                if let Some(b) = self.blocks.get_mut(id) {
                    b.mutator = MutatorState::ProcedureMutator {
                        params: params.clone(),
                    };
                }
                self.sync_procedure_param_fields(id);
                if matches!(kind.as_str(), "procedures_defnoreturn" | "procedures_defreturn")
                    && let Some(pname) = proc_name
                {
                    self.sync_matching_callers(&pname, &params);
                }
                true
            }
            _ => false,
        }
    }

    fn sync_matching_callers(&mut self, proc_name: &str, params: &[String]) {
        let caller_ids: Vec<(String, usize)> = self
            .blocks
            .values()
            .filter(|b| {
                matches!(
                    b.kind.as_str(),
                    "procedures_callnoreturn" | "procedures_callreturn"
                ) && procedure_name(b).as_deref() == Some(proc_name)
            })
            .map(|b| {
                let old_len = match &b.mutator {
                    MutatorState::ProcedureMutator { params: p } => p.len(),
                    _ => 0,
                };
                (b.id.clone(), old_len)
            })
            .collect();
        for (cid, old_len) in caller_ids {
            if params.len() < old_len {
                for idx in params.len()..old_len {
                    let slot = format!("ARG{idx}");
                    self.release_value_slot(&cid, &slot);
                }
            }
            if let Some(c) = self.blocks.get_mut(&cid) {
                c.mutator = MutatorState::ProcedureMutator {
                    params: params.to_vec(),
                };
            }
            self.sync_procedure_param_fields(&cid);
        }
    }

    pub(crate) fn sync_procedure_param_fields(&mut self, id: &str) {
        let Some(b) = self.blocks.get_mut(id) else {
            return;
        };
        let base_len = match b.kind.as_str() {
            "procedures_defnoreturn" => 3,
            "procedures_defreturn" => 4,
            "procedures_callnoreturn" | "procedures_callreturn" => 2,
            _ => return,
        };
        let MutatorState::ProcedureMutator { params } = &b.mutator else {
            return;
        };
        let is_call = matches!(
            b.kind.as_str(),
            "procedures_callnoreturn" | "procedures_callreturn"
        );
        let param_fields: Vec<BlockField> = params
            .iter()
            .map(|p| {
                let label = if is_call { format!("{p}:") } else { p.clone() };
                BlockField::Label {
                    text: label.clone(),
                    text_zh: label,
                }
            })
            .collect();
        if b.fields.len() > base_len {
            b.fields.truncate(base_len);
        }
        b.fields.extend(param_fields);
    }

    fn release_value_slot(&mut self, parent_id: &str, slot: &str) {
        let (active_id, saved_sh_id, px, py) = {
            let Some(parent) = self.blocks.get_mut(parent_id) else {
                return;
            };
            (
                parent.value_inputs.remove(slot),
                parent.shadow_inputs.remove(slot),
                parent.x,
                parent.y,
            )
        };
        if let Some(aid) = active_id {
            let is_sh = self.blocks.get(&aid).is_some_and(|b| b.is_shadow);
            if is_sh {
                self.remove_subtree_raw(&aid);
            } else {
                if let Some(child) = self.blocks.get_mut(&aid) {
                    child.parent = None;
                    child.parent_slot = None;
                    child.x = px + 36.0;
                    child.y = py + 36.0;
                }
                if !self.top_blocks.iter().any(|t| t == &aid) {
                    self.top_blocks.push(aid);
                }
            }
        }
        if let Some(sh_id) = saved_sh_id
            && self.blocks.contains_key(&sh_id)
        {
            self.remove_subtree_raw(&sh_id);
        }
    }

    fn release_statement_slot(&mut self, parent_id: &str, slot: &str) {
        let (child_id, px, py) = {
            let Some(parent) = self.blocks.get_mut(parent_id) else {
                return;
            };
            (parent.statement_inputs.remove(slot), parent.x, parent.y)
        };
        if let Some(cid) = child_id {
            if let Some(child) = self.blocks.get_mut(&cid) {
                child.parent = None;
                child.parent_slot = None;
                child.x = px + 36.0;
                child.y = py + 44.0;
            }
            if !self.top_blocks.iter().any(|t| t == &cid) {
                self.top_blocks.push(cid);
            }
        }
    }

    pub fn duplicate_subtree(&mut self, id: &str) -> Option<String> {
        let root = self.blocks.get(id)?;
        if root.is_shadow {
            return None;
        }
        let ids = self.collect_subtree_ids(id);
        if ids.is_empty() {
            return None;
        }
        let mut id_map: BTreeMap<String, String> = BTreeMap::new();
        for old_id in &ids {
            let new_id = self.allocate_id();
            id_map.insert(old_id.clone(), new_id);
        }
        let root_new_id = id_map.get(id)?.clone();
        for old_id in &ids {
            let Some(src) = self.blocks.get(old_id).cloned() else {
                continue;
            };
            let new_id = id_map[old_id].clone();
            let is_root = old_id == id;
            let value_inputs = src
                .value_inputs
                .into_iter()
                .filter_map(|(k, v)| id_map.get(&v).map(|nv| (k, nv.clone())))
                .collect();
            let shadow_inputs = src
                .shadow_inputs
                .into_iter()
                .filter_map(|(k, v)| id_map.get(&v).map(|nv| (k, nv.clone())))
                .collect();
            let statement_inputs = src
                .statement_inputs
                .into_iter()
                .filter_map(|(k, v)| id_map.get(&v).map(|nv| (k, nv.clone())))
                .collect();
            let next = src.next.and_then(|n| id_map.get(&n).cloned());
            let (parent, parent_slot) = if is_root {
                (None, None)
            } else {
                match src.parent.and_then(|p| id_map.get(&p).cloned()) {
                    Some(np) => (Some(np), src.parent_slot),
                    None => (None, None),
                }
            };
            let cloned = BlockInstance {
                id: new_id.clone(),
                x: src.x + 28.0,
                y: src.y + 28.0,
                value_inputs,
                shadow_inputs,
                statement_inputs,
                next,
                parent,
                parent_slot,
                ..src
            };
            self.blocks.insert(new_id, cloned);
        }
        self.top_blocks.push(root_new_id.clone());
        Some(root_new_id)
    }

    pub fn toggle_collapsed(&mut self, id: &str) -> bool {
        if let Some(b) = self.blocks.get_mut(id) {
            b.collapsed = !b.collapsed;
            return true;
        }
        false
    }

    pub fn toggle_disabled(&mut self, id: &str) -> bool {
        if let Some(b) = self.blocks.get_mut(id) {
            b.disabled = !b.disabled;
            return true;
        }
        false
    }

    pub fn delete_subtree(&mut self, id: &str) -> bool {
        let Some(root) = self.blocks.get(id).cloned() else {
            return false;
        };
        if root.is_shadow {
            return false;
        }
        let ids = self.collect_subtree_ids(id);
        if ids.is_empty() {
            return false;
        }
        // Snapshot the subtree BEFORE detaching so the root itself keeps clean None parent links.
        let mut snapshot_blocks = Vec::with_capacity(ids.len());
        for bid in &ids {
            if let Some(mut inst) = self.blocks.get(bid).cloned() {
                if bid == id {
                    inst.parent = None;
                    inst.parent_slot = None;
                }
                snapshot_blocks.push(inst);
            }
        }
        let entry = DeletedSubtree {
            root_id: root.id.clone(),
            root_kind: root.kind.clone(),
            root_category: root.category,
            blocks: snapshot_blocks,
        };
        self.trash.push(entry);
        if self.trash.len() > MAX_TRASH_ENTRIES {
            let excess = self.trash.len() - MAX_TRASH_ENTRIES;
            self.trash.drain(0..excess);
        }

        if let Some(parent_id) = root.parent.as_deref() {
            self.unlink_from_parent(parent_id, root.parent_slot.as_deref(), id, true);
        }
        self.remove_subtree_raw(id);
        true
    }

    fn remove_subtree_raw(&mut self, id: &str) {
        let ids = self.collect_subtree_ids(id);
        let id_set: BTreeSet<String> = ids.into_iter().collect();
        self.top_blocks.retain(|t| !id_set.contains(t));
        for bid in id_set {
            self.blocks.remove(&bid);
        }
    }

    pub fn restore_from_trash(&mut self, index: usize) -> Option<String> {
        if index >= self.trash.len() {
            return None;
        }
        let entry = self.trash.remove(index);
        if entry.blocks.is_empty() {
            return None;
        }
        let needs_remap = entry
            .blocks
            .iter()
            .any(|b| self.blocks.contains_key(&b.id));
        let mut id_map: BTreeMap<String, String> = BTreeMap::new();
        for b in &entry.blocks {
            let target = if needs_remap || self.blocks.contains_key(&b.id) {
                self.allocate_id()
            } else {
                self.bump_seq_for_id(&b.id);
                b.id.clone()
            };
            id_map.insert(b.id.clone(), target);
        }
        let restored_root = id_map.get(&entry.root_id)?.clone();
        for src in entry.blocks {
            let new_id = id_map[&src.id].clone();
            let is_root = src.id == entry.root_id;
            let value_inputs = src
                .value_inputs
                .into_iter()
                .filter_map(|(k, v)| id_map.get(&v).map(|nv| (k, nv.clone())))
                .collect();
            let shadow_inputs = src
                .shadow_inputs
                .into_iter()
                .filter_map(|(k, v)| id_map.get(&v).map(|nv| (k, nv.clone())))
                .collect();
            let statement_inputs = src
                .statement_inputs
                .into_iter()
                .filter_map(|(k, v)| id_map.get(&v).map(|nv| (k, nv.clone())))
                .collect();
            let next = src.next.and_then(|n| id_map.get(&n).cloned());
            let (parent, parent_slot) = if is_root {
                (None, None)
            } else {
                match src.parent.and_then(|p| id_map.get(&p).cloned()) {
                    Some(np) => (Some(np), src.parent_slot),
                    None => (None, None),
                }
            };
            for f in &src.fields {
                if let BlockField::Variable { var_name, .. } = f {
                    self.ensure_variable(var_name);
                }
            }
            self.blocks.insert(
                new_id.clone(),
                BlockInstance {
                    id: new_id,
                    value_inputs,
                    shadow_inputs,
                    statement_inputs,
                    next,
                    parent,
                    parent_slot,
                    ..src
                },
            );
        }
        self.top_blocks.push(restored_root.clone());
        Some(restored_root)
    }

    pub fn clean_up_blocks(&mut self) {
        let tops: Vec<String> = self
            .top_blocks
            .iter()
            .filter(|id| self.blocks.get(*id).is_some_and(|b| !b.is_shadow))
            .cloned()
            .collect();
        if tops.is_empty() {
            return;
        }
        const START_X: f32 = 36.0;
        const START_Y: f32 = 32.0;
        const GAP_Y: f32 = 48.0;
        const GAP_X: f32 = 64.0;
        const MAX_COL_HEIGHT: f32 = 860.0;

        let mut x = START_X;
        let mut y = START_Y;
        let mut col_max_w: f32 = 0.0;

        for top_id in tops {
            let mut visited = BTreeSet::new();
            let (w, h) = self.estimate_stack_size(&top_id, &mut visited);
            if y > START_Y && y + h > MAX_COL_HEIGHT {
                x += col_max_w + GAP_X;
                y = START_Y;
                col_max_w = 0.0;
            }
            if let Some(b) = self.blocks.get_mut(&top_id) {
                b.x = x;
                b.y = y;
            }
            y += h + GAP_Y;
            col_max_w = col_max_w.max(w);
        }
    }

    fn estimate_stack_size(&self, id: &str, visited: &mut BTreeSet<String>) -> (f32, f32) {
        if !visited.insert(id.to_owned()) {
            return (0.0, 0.0);
        }
        let Some(block) = self.blocks.get(id) else {
            return (0.0, 0.0);
        };
        let (self_w, self_h) = self.estimate_single_block_size(block, visited);
        let mut total_w = self_w;
        let mut total_h = self_h;
        if let Some(next_id) = block.next.as_deref() {
            let (nw, nh) = self.estimate_stack_size(next_id, visited);
            total_w = total_w.max(nw);
            total_h += nh + 4.0;
        }
        (total_w, total_h)
    }

    fn estimate_single_block_size(
        &self,
        block: &BlockInstance,
        visited: &mut BTreeSet<String>,
    ) -> (f32, f32) {
        if block.collapsed {
            return (220.0, 38.0);
        }
        let mut max_row_w: f32 = 160.0;
        let mut total_h: f32 = match block.shape {
            BlockShapeKind::Hat => 16.0,
            _ => 8.0,
        };
        let rows = self.effective_rows(block);
        for row in rows {
            match row {
                BlockRowSpec::Inline { segments } => {
                    let mut row_w: f32 = 36.0;
                    let mut row_h: f32 = 34.0;
                    for seg in segments {
                        match seg {
                            RowSegment::Field(idx) => {
                                if let Some(f) = block.fields.get(idx) {
                                    let txt = f.display_text(false);
                                    row_w += txt.chars().count() as f32 * 8.5 + 22.0;
                                }
                            }
                            RowSegment::ValueInput(name) => {
                                if let Some(cid) = block.value_inputs.get(&name) {
                                    if visited.insert(cid.clone()) {
                                        if let Some(child) = self.blocks.get(cid) {
                                            let (cw, ch) =
                                                self.estimate_single_block_size(child, visited);
                                            row_w += cw + 12.0;
                                            row_h = row_h.max(ch + 10.0);
                                        }
                                    } else {
                                        row_w += 52.0;
                                    }
                                } else {
                                    row_w += 48.0;
                                }
                            }
                        }
                    }
                    max_row_w = max_row_w.max(row_w);
                    total_h += row_h + 6.0;
                }
                BlockRowSpec::StatementMouth { name, .. } => {
                    if let Some(cid) = block.statement_inputs.get(&name) {
                        let (cw, ch) = self.estimate_stack_size(cid, visited);
                        max_row_w = max_row_w.max(cw + 36.0);
                        total_h += ch.max(32.0) + 28.0;
                    } else {
                        total_h += 54.0;
                    }
                }
            }
        }
        (max_row_w, total_h.max(40.0))
    }

    fn snapshot(&self) -> WorkspaceSnapshot {
        WorkspaceSnapshot {
            blocks: self.blocks.clone(),
            top_blocks: self.top_blocks.clone(),
            variables: self.variables.clone(),
            next_seq: self.next_seq,
        }
    }

    fn apply_snapshot(&mut self, snap: WorkspaceSnapshot) {
        self.blocks = snap.blocks;
        self.top_blocks = snap.top_blocks;
        self.variables = snap.variables;
        self.next_seq = snap.next_seq;
    }

    pub fn push_undo_snapshot(&mut self) {
        self.undo_stack.push(self.snapshot());
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(self.snapshot());
        self.apply_snapshot(prev);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(self.snapshot());
        self.apply_snapshot(next);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn to_blockly_json(&self) -> BlocklyJsonDocument {
        let variables = self
            .variables
            .iter()
            .map(|name| BlocklyVariableDef {
                id: format!("var_{name}"),
                name: name.clone(),
            })
            .collect();
        let blocks = self
            .top_blocks
            .iter()
            .filter_map(|id| self.blocks.get(id))
            .filter(|b| !b.is_shadow)
            .map(|b| self.serialize_node(b, true))
            .collect();
        BlocklyJsonDocument {
            blocks: BlocklyJsonBlocksSection {
                language_version: 10,
                blocks,
            },
            variables,
        }
    }

    fn serialize_node(&self, block: &BlockInstance, include_xy: bool) -> BlocklyJsonNode {
        let mut fields = BTreeMap::new();
        for f in &block.fields {
            match f {
                BlockField::Label { .. } => {}
                BlockField::NumberInput { name, value, .. } => {
                    let v = if value.is_finite()
                        && (*value - value.round()).abs() < 1e-9
                        && value.abs() < 9_007_199_254_740_992.0
                    {
                        serde_json::json!(value.round() as i64)
                    } else if value.is_finite() {
                        serde_json::json!(*value)
                    } else {
                        serde_json::json!(0)
                    };
                    fields.insert(name.clone(), v);
                }
                BlockField::TextInput { name, value }
                | BlockField::Dropdown { name, value, .. } => {
                    fields.insert(name.clone(), serde_json::Value::String(value.clone()));
                }
                BlockField::Checkbox { name, checked } => {
                    fields.insert(name.clone(), serde_json::Value::Bool(*checked));
                }
                BlockField::Colour { name, hex } => {
                    fields.insert(name.clone(), serde_json::Value::String(hex.clone()));
                }
                BlockField::Variable { name, var_name } => {
                    fields.insert(name.clone(), serde_json::Value::String(var_name.clone()));
                }
            }
        }

        let mut input_keys = BTreeSet::new();
        input_keys.extend(block.value_inputs.keys().cloned());
        input_keys.extend(block.shadow_inputs.keys().cloned());
        input_keys.extend(block.statement_inputs.keys().cloned());

        let mut inputs = BTreeMap::new();
        for key in input_keys {
            if let Some(stmt_id) = block.statement_inputs.get(&key) {
                if let Some(stmt_blk) = self.blocks.get(stmt_id) {
                    inputs.insert(
                        key,
                        BlocklyJsonConnection {
                            block: Some(self.serialize_node(stmt_blk, false)),
                            shadow: None,
                        },
                    );
                }
                continue;
            }
            let active_blk = block
                .value_inputs
                .get(&key)
                .and_then(|id| self.blocks.get(id));
            let saved_shadow = block
                .shadow_inputs
                .get(&key)
                .and_then(|id| self.blocks.get(id));
            let block_node = active_blk
                .filter(|b| !b.is_shadow)
                .map(|b| self.serialize_node(b, false));
            let shadow_node = saved_shadow
                .or_else(|| active_blk.filter(|b| b.is_shadow))
                .map(|b| self.serialize_node(b, false));
            if block_node.is_some() || shadow_node.is_some() {
                inputs.insert(
                    key,
                    BlocklyJsonConnection {
                        block: block_node,
                        shadow: shadow_node,
                    },
                );
            }
        }

        let next = block
            .next
            .as_deref()
            .and_then(|nid| self.blocks.get(nid))
            .map(|nb| {
                Box::new(BlocklyJsonConnection {
                    block: Some(self.serialize_node(nb, false)),
                    shadow: None,
                })
            });

        let extra_state = if block.mutator == MutatorState::None {
            None
        } else {
            Some(block.mutator.clone())
        };

        BlocklyJsonNode {
            kind: block.kind.clone(),
            id: block.id.clone(),
            x: include_xy.then_some(block.x),
            y: include_xy.then_some(block.y),
            collapsed: block.collapsed,
            enabled: !block.disabled,
            fields,
            inputs,
            next,
            extra_state,
        }
    }

    pub fn to_json_string(&self) -> Result<String, String> {
        serde_json::to_string_pretty(&self.to_blockly_json()).map_err(|e| e.to_string())
    }

    pub fn from_blockly_json(doc: &BlocklyJsonDocument) -> Result<Self, String> {
        let mut ws = Self::new();
        for var in &doc.variables {
            ws.ensure_variable(&var.name);
        }
        for node in &doc.blocks.blocks {
            let root_id = ws.deserialize_node(node, None, None, false)?;
            ws.top_blocks.push(root_id);
        }
        Ok(ws)
    }

    fn deserialize_node(
        &mut self,
        node: &BlocklyJsonNode,
        parent: Option<&str>,
        parent_slot: Option<&str>,
        is_shadow: bool,
    ) -> Result<String, String> {
        let def = super::presets::find_definition(&node.kind)
            .ok_or_else(|| format!("unknown block kind: {}", node.kind))?;
        if self.blocks.contains_key(&node.id) {
            return Err(format!("duplicate block id in json: {}", node.id));
        }
        self.bump_seq_for_id(&node.id);
        let mut fields = def.default_fields.clone();
        for f in &mut fields {
            let Some(fname) = f.field_name().map(str::to_owned) else {
                continue;
            };
            let Some(raw) = node.fields.get(&fname) else {
                continue;
            };
            match f {
                BlockField::Label { .. } => {}
                BlockField::NumberInput { value, .. } => {
                    if let Some(n) = raw.as_f64() {
                        *value = n;
                    } else if let Some(s) = raw.as_str()
                        && let Ok(n) = s.trim().parse::<f64>()
                    {
                        *value = n;
                    }
                }
                BlockField::TextInput { value, .. }
                | BlockField::Dropdown { value, .. } => {
                    if let Some(s) = raw.as_str() {
                        *value = s.to_owned();
                    }
                }
                BlockField::Checkbox { checked, .. } => {
                    if let Some(b) = raw.as_bool() {
                        *checked = b;
                    }
                }
                BlockField::Colour { hex, .. } => {
                    if let Some(s) = raw.as_str() {
                        *hex = s.to_owned();
                    }
                }
                BlockField::Variable { var_name, .. } => {
                    if let Some(s) = raw.as_str() {
                        *var_name = s.to_owned();
                        self.ensure_variable(s);
                    }
                }
            }
        }
        let mutator = node
            .extra_state
            .clone()
            .unwrap_or_else(|| def.default_mutator.clone());
        let inst = BlockInstance {
            id: node.id.clone(),
            kind: def.kind.clone(),
            category: def.category,
            shape: def.shape,
            x: node.x.unwrap_or(0.0),
            y: node.y.unwrap_or(0.0),
            is_shadow,
            collapsed: node.collapsed,
            disabled: !node.enabled,
            fields,
            mutator,
            value_inputs: BTreeMap::new(),
            shadow_inputs: BTreeMap::new(),
            statement_inputs: BTreeMap::new(),
            next: None,
            parent: parent.map(str::to_owned),
            parent_slot: parent_slot.map(str::to_owned),
        };
        let id = inst.id.clone();
        self.blocks.insert(id.clone(), inst);
        self.sync_procedure_param_fields(&id);

        for (input_name, conn) in &node.inputs {
            let is_stmt = self
                .blocks
                .get(&id)
                .is_some_and(|b| self.has_statement_mouth(b, input_name));
            if is_stmt {
                if let Some(stmt_node) = &conn.block {
                    let cid = self.deserialize_node(stmt_node, Some(&id), Some(input_name), false)?;
                    if let Some(owner) = self.blocks.get_mut(&id) {
                        owner.statement_inputs.insert(input_name.clone(), cid);
                    }
                }
            } else {
                let has_real_block = conn.block.is_some();
                if let Some(sh_node) = &conn.shadow {
                    let sh_parent = (!has_real_block).then_some(id.as_str());
                    let sh_slot = (!has_real_block).then_some(input_name.as_str());
                    let sh_id = self.deserialize_node(sh_node, sh_parent, sh_slot, true)?;
                    if let Some(owner) = self.blocks.get_mut(&id) {
                        owner.shadow_inputs.insert(input_name.clone(), sh_id.clone());
                        if !has_real_block {
                            owner.value_inputs.insert(input_name.clone(), sh_id);
                        }
                    }
                }
                if let Some(val_node) = &conn.block {
                    let val_id =
                        self.deserialize_node(val_node, Some(&id), Some(input_name), false)?;
                    if let Some(owner) = self.blocks.get_mut(&id) {
                        owner.value_inputs.insert(input_name.clone(), val_id);
                    }
                }
            }
        }

        if let Some(next_conn) = &node.next
            && let Some(next_node) = &next_conn.block
        {
            let next_id = self.deserialize_node(next_node, Some(&id), Some(SLOT_NEXT), false)?;
            if let Some(owner) = self.blocks.get_mut(&id) {
                owner.next = Some(next_id);
            }
        }
        Ok(id)
    }

    pub fn from_json_string(raw: &str) -> Result<Self, String> {
        let doc: BlocklyJsonDocument = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        Self::from_blockly_json(&doc)
    }

    /// Collects `id` and all owned descendants (active values, hidden shadows, statements, next).
    pub fn collect_subtree_ids(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        self.collect_subtree_dfs(id, &mut seen, &mut out);
        out
    }

    fn collect_subtree_dfs(&self, id: &str, seen: &mut BTreeSet<String>, out: &mut Vec<String>) {
        if !seen.insert(id.to_owned()) {
            return;
        }
        let Some(b) = self.blocks.get(id) else {
            return;
        };
        out.push(id.to_owned());
        for cid in b.value_inputs.values() {
            self.collect_subtree_dfs(cid, seen, out);
        }
        for sid in b.shadow_inputs.values() {
            self.collect_subtree_dfs(sid, seen, out);
        }
        for cid in b.statement_inputs.values() {
            self.collect_subtree_dfs(cid, seen, out);
        }
        if let Some(nid) = b.next.as_deref() {
            self.collect_subtree_dfs(nid, seen, out);
        }
    }

    pub fn collect_chain_ids(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = Some(id.to_owned());
        while let Some(cid) = cur {
            if out.contains(&cid) {
                break;
            }
            if let Some(b) = self.blocks.get(&cid) {
                out.push(cid);
                cur = b.next.clone();
            } else {
                break;
            }
        }
        out
    }

    fn chain_tail_id(&self, id: &str) -> String {
        let chain = self.collect_chain_ids(id);
        chain.last().cloned().unwrap_or_else(|| id.to_owned())
    }

    pub fn is_descendant(&self, ancestor_id: &str, candidate_id: &str) -> bool {
        if ancestor_id == candidate_id {
            return false;
        }
        self.collect_subtree_ids(ancestor_id)
            .iter()
            .skip(1)
            .any(|id| id == candidate_id)
    }

    pub fn block_count(&self) -> usize {
        self.blocks.values().filter(|b| !b.is_shadow).count()
    }

    pub fn total_block_count(&self) -> usize {
        self.blocks.len()
    }

    fn ensure_variable(&mut self, name: &str) {
        if !name.is_empty() && !self.variables.iter().any(|v| v == name) {
            self.variables.push(name.to_owned());
        }
    }

    fn bump_seq_for_id(&mut self, id: &str) {
        if let Some(rest) = id.strip_prefix("blk_") {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<u64>()
                && n > self.next_seq
            {
                self.next_seq = n;
            }
        }
    }
}

fn build_chunked_item_rows(block: &BlockInstance, count: usize) -> Vec<BlockRowSpec> {
    const ITEMS_PER_ROW: usize = 4;
    if count == 0 {
        let segments = if block.fields.is_empty() {
            Vec::new()
        } else {
            vec![RowSegment::Field(0)]
        };
        return vec![BlockRowSpec::Inline { segments }];
    }
    let mut rows = Vec::new();
    let mut start = 0;
    while start < count {
        let end = (start + ITEMS_PER_ROW).min(count);
        let mut segments = Vec::with_capacity(end - start + 1);
        if start == 0 && !block.fields.is_empty() {
            segments.push(RowSegment::Field(0));
        }
        for i in start..end {
            segments.push(RowSegment::ValueInput(format!("ADD{i}")));
        }
        rows.push(BlockRowSpec::Inline { segments });
        start = end;
    }
    rows
}

fn parse_indexed_slot(input_name: &str, prefix: &str) -> Option<usize> {
    input_name.strip_prefix(prefix)?.parse::<usize>().ok()
}

fn procedure_name(block: &BlockInstance) -> Option<String> {
    block.fields.iter().find_map(|f| match f {
        BlockField::TextInput { name, value } if name == "NAME" => Some(value.clone()),
        _ => None,
    })
}

fn apply_shadow_default(fields: &mut [BlockField], raw_default: &str) {
    for f in fields {
        match f {
            BlockField::Label { .. } => {}
            BlockField::NumberInput { value, .. } => {
                if let Ok(v) = raw_default.trim().parse::<f64>() {
                    *value = v;
                }
                return;
            }
            BlockField::TextInput { value, .. } => {
                *value = raw_default.to_owned();
                return;
            }
            BlockField::Dropdown { value, .. } => {
                *value = raw_default.to_owned();
                return;
            }
            BlockField::Checkbox { checked, .. } => {
                *checked = matches!(raw_default, "true" | "TRUE" | "1");
                return;
            }
            BlockField::Colour { hex, .. } => {
                *hex = raw_default.to_owned();
                return;
            }
            BlockField::Variable { var_name, .. } => {
                *var_name = raw_default.to_owned();
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blockly::presets::load_preset;

    #[test]
    fn category_palette_matches_classic_blockly() {
        assert_eq!(BlockCategory::ALL.len(), 9);
        assert_eq!(BlockCategory::Events.hex_rgb(), 0xFFAB19);
        assert_eq!(BlockCategory::Logic.hex_rgb(), 0x5B80A5);
        assert_eq!(BlockCategory::Loops.hex_rgb(), 0x5BA55B);
        assert_eq!(BlockCategory::Math.hex_rgb(), 0x5B67A5);
        assert_eq!(BlockCategory::Text.hex_rgb(), 0x5BA58C);
        assert_eq!(BlockCategory::Lists.hex_rgb(), 0x745BA5);
        assert_eq!(BlockCategory::Variables.hex_rgb(), 0xA55B80);
        assert_eq!(BlockCategory::Functions.hex_rgb(), 0x995BA5);
        assert_eq!(BlockCategory::Hardware.hex_rgb(), 0x00A4A6);
    }

    #[test]
    fn value_check_compatibility_matrix() {
        assert!(ValueCheck::Number.is_compatible_with(ValueCheck::Number));
        assert!(ValueCheck::Number.is_compatible_with(ValueCheck::Any));
        assert!(ValueCheck::Any.is_compatible_with(ValueCheck::Boolean));
        assert!(!ValueCheck::Number.is_compatible_with(ValueCheck::Boolean));
        assert!(!ValueCheck::String.is_compatible_with(ValueCheck::Number));
        assert!(!ValueCheck::List.is_compatible_with(ValueCheck::Colour));
    }

    #[test]
    fn shadow_block_spawn_replace_restore_and_cleanup() {
        let mut ws = BlockWorkspace::new();
        let add_id = ws.create_block("math_arithmetic", 0.0, 0.0).unwrap();
        let shadow_a = ws.get(&add_id).unwrap().shadow_inputs["A"].clone();
        assert!(ws.get(&shadow_a).unwrap().is_shadow);
        assert_eq!(ws.get(&add_id).unwrap().value_inputs["A"], shadow_a);
        assert_eq!(ws.get(&shadow_a).unwrap().parent.as_deref(), Some(add_id.as_str()));
        assert_eq!(ws.block_count(), 1);
        assert_eq!(ws.total_block_count(), 3); // add + shadow A + shadow B

        // Plug a real number block into A: shadow stays tucked in shadow_inputs with parent = None.
        let num_id = ws.create_block("math_number", 100.0, 0.0).unwrap();
        assert!(ws.connect_value(&add_id, "A", &num_id));
        assert_eq!(ws.get(&add_id).unwrap().value_inputs["A"], num_id);
        assert_eq!(ws.get(&add_id).unwrap().shadow_inputs["A"], shadow_a);
        assert_eq!(ws.get(&shadow_a).unwrap().parent, None);
        assert!(!ws.top_blocks.contains(&shadow_a));
        assert!(!ws.top_blocks.contains(&num_id));
        assert!(ws.is_connected_real_value(&add_id, "A"));

        // Reject connecting shadows manually.
        assert!(!ws.can_connect_value(&add_id, "B", &shadow_a));

        // Detach real block: shadow A restores automatically!
        assert!(ws.detach_block(&num_id));
        assert_eq!(ws.get(&add_id).unwrap().value_inputs["A"], shadow_a);
        assert_eq!(ws.get(&shadow_a).unwrap().parent.as_deref(), Some(add_id.as_str()));
        assert_eq!(ws.get(&shadow_a).unwrap().parent_slot.as_deref(), Some("A"));
        assert!(ws.top_blocks.contains(&num_id));
        assert!(!ws.is_connected_real_value(&add_id, "A"));

        // Re-plug real block then delete owner: hidden shadow is deleted cleanly too.
        assert!(ws.connect_value(&add_id, "A", &num_id));
        assert!(ws.delete_subtree(&add_id));
        assert_eq!(ws.total_block_count(), 0);
        assert_eq!(ws.trash.len(), 1);
        assert_eq!(ws.trash[0].blocks.len(), 4); // add + num + shadow A + shadow B
    }

    #[test]
    fn connection_validation_rejects_cycles_types_and_shapes() {
        let mut ws = BlockWorkspace::new();
        let hat = ws.create_block("event_when_start", 0.0, 0.0).unwrap();
        let stmt1 = ws.create_block("text_print", 0.0, 60.0).unwrap();
        let stmt2 = ws.create_block("hw_sleep_ms", 0.0, 120.0).unwrap();
        let term = ws.create_block("controls_flow_statements", 0.0, 180.0).unwrap();
        let num = ws.create_block("math_number", 200.0, 0.0).unwrap();
        let bool_blk = ws.create_block("logic_boolean", 200.0, 60.0).unwrap();
        let add = ws.create_block("math_arithmetic", 200.0, 120.0).unwrap();
        let if_blk = ws.create_block("controls_if", 300.0, 0.0).unwrap();

        // Hat has no previous; Terminal has no next; Value has no statement links.
        assert!(!ws.can_connect_next(&stmt1, &hat));
        assert!(!ws.can_connect_next(&term, &stmt1));
        assert!(!ws.can_connect_next(&num, &stmt1));
        assert!(!ws.can_connect_value(&if_blk, "IF0", &num)); // Boolean != Number
        assert!(ws.can_connect_value(&if_blk, "IF0", &bool_blk));
        assert!(!ws.can_connect_value(&add, "A", &bool_blk)); // Number != Boolean
        assert!(ws.can_connect_value(&add, "A", &num));

        // Self-connection and cycle rejection.
        assert!(!ws.can_connect_value(&add, "A", &add));
        assert!(ws.connect_next(&hat, &stmt1));
        assert!(ws.connect_next(&stmt1, &stmt2));
        assert!(!ws.can_connect_next(&stmt2, &hat));
        assert!(!ws.can_connect_next(&stmt2, &stmt1));
        assert!(ws.is_descendant(&hat, &stmt2));

        // Terminal cannot be spliced in front of an existing `next`.
        assert!(!ws.can_connect_next(&hat, &term));
        // Statement CAN be spliced between hat and stmt1.
        let stmt3 = ws.create_block("hw_gpio_write", 0.0, 240.0).unwrap();
        assert!(ws.connect_next(&hat, &stmt3));
        assert_eq!(ws.get(&hat).unwrap().next.as_deref(), Some(stmt3.as_str()));
        assert_eq!(ws.get(&stmt3).unwrap().next.as_deref(), Some(stmt1.as_str()));
        assert_eq!(ws.get(&stmt1).unwrap().parent.as_deref(), Some(stmt3.as_str()));
    }

    #[test]
    fn all_four_mutators_update_rows_and_detach_removed_children() {
        let mut ws = BlockWorkspace::new();

        // 1. IfMutator
        let if_id = ws.create_block("controls_if", 0.0, 0.0).unwrap();
        assert_eq!(ws.effective_rows(ws.get(&if_id).unwrap()).len(), 2); // IF0, DO0
        assert!(ws.mutate_block(&if_id, MutatorAction::AddElseIf));
        assert!(ws.mutate_block(&if_id, MutatorAction::ToggleElse));
        assert_eq!(ws.effective_rows(ws.get(&if_id).unwrap()).len(), 5); // IF0,DO0,IF1,DO1,ELSE
        assert_eq!(
            ws.effective_input_check(ws.get(&if_id).unwrap(), "IF1"),
            ValueCheck::Boolean
        );
        let cond1 = ws.create_block("logic_boolean", 10.0, 10.0).unwrap();
        let do1 = ws.create_block("text_print", 10.0, 20.0).unwrap();
        let els = ws.create_block("hw_sleep_ms", 10.0, 30.0).unwrap();
        assert!(ws.connect_value(&if_id, "IF1", &cond1));
        assert!(ws.connect_statement(&if_id, "DO1", &do1));
        assert!(ws.connect_statement(&if_id, "ELSE", &els));
        assert!(ws.mutate_block(&if_id, MutatorAction::RemoveElseIf));
        assert!(ws.top_blocks.contains(&cond1));
        assert!(ws.top_blocks.contains(&do1));
        assert!(ws.mutate_block(&if_id, MutatorAction::ToggleElse));
        assert!(ws.top_blocks.contains(&els));
        assert_eq!(ws.effective_rows(ws.get(&if_id).unwrap()).len(), 2);

        // 2. ListCreateMutator
        let list_id = ws.create_block("lists_create_with", 0.0, 200.0).unwrap();
        assert_eq!(
            ws.effective_input_check(ws.get(&list_id).unwrap(), "ADD2"),
            ValueCheck::Any
        );
        let n_id = ws.create_block("math_number", 0.0, 250.0).unwrap();
        assert!(ws.connect_value(&list_id, "ADD2", &n_id));
        assert!(ws.mutate_block(&list_id, MutatorAction::RemoveItem));
        assert!(ws.top_blocks.contains(&n_id));
        for _ in 0..20 {
            let _ = ws.mutate_block(&list_id, MutatorAction::AddItem);
        }
        assert!(matches!(
            ws.get(&list_id).unwrap().mutator,
            MutatorState::ListCreateMutator {
                item_count: MAX_MUTATOR_ITEMS
            }
        ));

        // 3. TextJoinMutator
        let join_id = ws.create_block("text_join", 0.0, 320.0).unwrap();
        assert!(ws.mutate_block(&join_id, MutatorAction::AddItem));
        assert!(matches!(
            ws.get(&join_id).unwrap().mutator,
            MutatorState::TextJoinMutator { item_count: 3 }
        ));
        assert!(ws.mutate_block(&join_id, MutatorAction::RemoveItem));
        assert!(ws.mutate_block(&join_id, MutatorAction::RemoveItem));
        assert!(ws.mutate_block(&join_id, MutatorAction::RemoveItem));
        assert!(!ws.mutate_block(&join_id, MutatorAction::RemoveItem));

        // 4. ProcedureMutator (propagating def -> matching call)
        let def_id = ws.create_block("procedures_defreturn", 0.0, 420.0).unwrap();
        assert!(ws.set_field_text(&def_id, "NAME", "scale"));
        let call_id = ws.create_block("procedures_callreturn", 200.0, 420.0).unwrap();
        assert!(ws.set_field_text(&call_id, "NAME", "scale"));
        assert!(ws.mutate_block(&def_id, MutatorAction::AddParam("x".to_owned())));
        assert_eq!(
            ws.effective_input_check(ws.get(&call_id).unwrap(), "ARG0"),
            ValueCheck::Any
        );
        let arg0 = ws.create_block("math_number", 0.0, 500.0).unwrap();
        assert!(ws.connect_value(&call_id, "ARG0", &arg0));
        assert!(ws.mutate_block(&def_id, MutatorAction::RemoveParam));
        assert!(ws.top_blocks.contains(&arg0));
    }

    #[test]
    fn json_round_trip_preserves_all_presets_losslessly() {
        for preset in BlocklyPreset::ALL {
            let ws = load_preset(preset, false);
            let doc = ws.to_blockly_json();
            assert_eq!(doc.blocks.language_version, 10);
            let raw = ws.to_json_string().expect("serialize json");
            let restored = BlockWorkspace::from_json_string(&raw).expect("deserialize json");
            assert_eq!(restored.block_count(), ws.block_count(), "preset {preset:?}");
            assert_eq!(
                restored.total_block_count(),
                ws.total_block_count(),
                "preset {preset:?}"
            );
            assert_eq!(restored.top_blocks, ws.top_blocks, "preset {preset:?}");
            assert_eq!(restored.variables, ws.variables, "preset {preset:?}");
            assert_eq!(restored.blocks, ws.blocks, "preset {preset:?}");
            assert!(restored.next_seq >= ws.next_seq, "preset {preset:?}");
        }
    }

    #[test]
    fn json_round_trip_preserves_tucked_shadow_collapsed_and_disabled() {
        let mut ws = BlockWorkspace::new();
        let add = ws.create_block("math_arithmetic", 40.0, 50.0).unwrap();
        let sh_a = ws.get(&add).unwrap().shadow_inputs["A"].clone();
        let num = ws.create_block("math_number", 0.0, 0.0).unwrap();
        ws.set_field_number(&num, "NUM", 42.0);
        assert!(ws.connect_value(&add, "A", &num));
        ws.toggle_collapsed(&add);
        ws.toggle_disabled(&add);

        let raw = ws.to_json_string().unwrap();
        let restored = BlockWorkspace::from_json_string(&raw).unwrap();
        let r_add = restored.get(&add).unwrap();
        assert!(r_add.collapsed);
        assert!(r_add.disabled);
        assert_eq!(r_add.value_inputs["A"], num);
        assert_eq!(r_add.shadow_inputs["A"], sh_a);
        assert_eq!(restored.get(&sh_a).unwrap().parent, None);
    }

    #[test]
    fn undo_redo_duplicate_trashcan_and_cleanup() {
        let mut ws = BlockWorkspace::new();
        ws.push_undo_snapshot();
        let root = ws.create_block("event_when_start", 10.0, 10.0).unwrap();
        let print = ws.create_block("text_print", 10.0, 60.0).unwrap();
        assert!(ws.connect_next(&root, &print));

        let dup = ws.duplicate_subtree(&root).unwrap();
        assert_eq!(ws.block_count(), 4);
        assert_eq!(ws.get(&dup).unwrap().x, 38.0);
        assert_eq!(ws.get(&dup).unwrap().y, 38.0);

        // Delete duplicate into trash and restore it cleanly.
        assert!(ws.delete_subtree(&dup));
        assert_eq!(ws.trash.len(), 1);
        assert_eq!(ws.block_count(), 2);
        let restored_id = ws.restore_from_trash(0).unwrap();
        assert_eq!(ws.trash.len(), 0);
        assert_eq!(ws.block_count(), 4);
        assert_eq!(restored_id, dup);

        // Clean up guarantees non-overlapping vertical placement.
        ws.clean_up_blocks();
        let y0 = ws.get(&root).unwrap().y;
        let y1 = ws.get(&restored_id).unwrap().y;
        assert!(y1 > y0 + 60.0);

        // Undo restores initial empty snapshot; redo brings everything back.
        assert!(ws.can_undo());
        assert!(ws.undo());
        assert_eq!(ws.block_count(), 0);
        assert!(ws.can_redo());
        assert!(ws.redo());
        assert_eq!(ws.block_count(), 4);
    }

    #[test]
    fn trashcan_caps_at_max_entries() {
        let mut ws = BlockWorkspace::new();
        for i in 0..(MAX_TRASH_ENTRIES + 5) {
            let id = ws.create_block("math_number", i as f32, 0.0).unwrap();
            assert!(ws.delete_subtree(&id));
        }
        assert_eq!(ws.trash.len(), MAX_TRASH_ENTRIES);
    }
}
