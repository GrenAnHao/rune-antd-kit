//! Standard Blockly block catalog (45 definitions across 9 categories) and 5 flagship presets.

use std::sync::OnceLock;

use super::model::{
    BlockCategory, BlockDefinition, BlockField, BlockRowSpec, BlockShapeKind, BlockWorkspace,
    BlocklyPreset, ConnectionKind, MutatorState, RowSegment, ValueCheck,
};

static CATALOG: OnceLock<Vec<BlockDefinition>> = OnceLock::new();

pub fn block_catalog() -> &'static [BlockDefinition] {
    CATALOG.get_or_init(build_catalog).as_slice()
}

pub fn find_definition(kind: &str) -> Option<&'static BlockDefinition> {
    block_catalog().iter().find(|d| d.kind == kind)
}

pub fn catalog_by_category(cat: BlockCategory) -> Vec<&'static BlockDefinition> {
    block_catalog()
        .iter()
        .filter(|d| d.category == cat)
        .collect()
}

fn lbl(text: &str, text_zh: &str) -> BlockField {
    BlockField::Label {
        text: text.to_owned(),
        text_zh: text_zh.to_owned(),
    }
}

fn num_field(name: &str, value: f64, min: Option<f64>, max: Option<f64>, step: Option<f64>) -> BlockField {
    BlockField::NumberInput {
        name: name.to_owned(),
        value,
        min,
        max,
        step,
    }
}

fn text_field(name: &str, value: &str) -> BlockField {
    BlockField::TextInput {
        name: name.to_owned(),
        value: value.to_owned(),
    }
}

fn drop_field(name: &str, default_val: &str, options: &[(&str, &str)]) -> BlockField {
    BlockField::Dropdown {
        name: name.to_owned(),
        value: default_val.to_owned(),
        options: options
            .iter()
            .map(|(id, label)| ((*id).to_owned(), (*label).to_owned()))
            .collect(),
    }
}

fn check_field(name: &str, checked: bool) -> BlockField {
    BlockField::Checkbox {
        name: name.to_owned(),
        checked,
    }
}

fn colour_field(name: &str, hex: &str) -> BlockField {
    BlockField::Colour {
        name: name.to_owned(),
        hex: hex.to_owned(),
    }
}

fn var_field(name: &str, var_name: &str) -> BlockField {
    BlockField::Variable {
        name: name.to_owned(),
        var_name: var_name.to_owned(),
    }
}

fn val_in(name: &str, check: ValueCheck, shadow: Option<(&str, &str)>) -> ConnectionKind {
    ConnectionKind::InputValue {
        name: name.to_owned(),
        check,
        shadow_kind: shadow.map(|(k, _)| k.to_owned()),
        shadow_default: shadow.map(|(_, d)| d.to_owned()),
    }
}

fn stmt_in(name: &str) -> ConnectionKind {
    ConnectionKind::InputStatement {
        name: name.to_owned(),
    }
}

fn inline(segments: Vec<RowSegment>) -> BlockRowSpec {
    BlockRowSpec::Inline { segments }
}

fn mouth(name: &str, label: &str, label_zh: &str) -> BlockRowSpec {
    BlockRowSpec::StatementMouth {
        name: name.to_owned(),
        label: label.to_owned(),
        label_zh: label_zh.to_owned(),
    }
}

fn rf(idx: usize) -> RowSegment {
    RowSegment::Field(idx)
}

fn rv(name: &str) -> RowSegment {
    RowSegment::ValueInput(name.to_owned())
}

#[allow(clippy::too_many_arguments)]
fn make_def(
    kind: &str,
    category: BlockCategory,
    shape: BlockShapeKind,
    label: &str,
    label_zh: &str,
    tooltip: &str,
    tooltip_zh: &str,
    default_fields: Vec<BlockField>,
    extra_connections: Vec<ConnectionKind>,
    rows: Vec<BlockRowSpec>,
    default_mutator: MutatorState,
) -> BlockDefinition {
    let (has_previous, has_next, output_check) = match shape {
        BlockShapeKind::Hat => (false, !matches!(kind, "procedures_defnoreturn" | "procedures_defreturn"), None),
        BlockShapeKind::Statement => (true, true, None),
        BlockShapeKind::Terminal => (true, false, None),
        BlockShapeKind::Value => (false, false, Some(ValueCheck::Any)),
        BlockShapeKind::Boolean => (false, false, Some(ValueCheck::Boolean)),
    };
    let explicit_output = extra_connections.iter().find_map(|c| match c {
        ConnectionKind::OutputValue(check) => Some(*check),
        _ => None,
    });
    let output_check = explicit_output.or(output_check);

    let mut connections = Vec::with_capacity(extra_connections.len() + 2);
    if has_previous {
        connections.push(ConnectionKind::PreviousStatement);
    }
    if has_next {
        connections.push(ConnectionKind::NextStatement);
    }
    if explicit_output.is_none()
        && let Some(check) = output_check
    {
        connections.push(ConnectionKind::OutputValue(check));
    }
    connections.extend(extra_connections);

    BlockDefinition {
        kind: kind.to_owned(),
        category,
        shape,
        label: label.to_owned(),
        label_zh: label_zh.to_owned(),
        tooltip: tooltip.to_owned(),
        tooltip_zh: tooltip_zh.to_owned(),
        has_previous,
        has_next,
        output_check,
        default_fields,
        connections,
        rows,
        default_mutator,
    }
}

const PIN_OPTIONS: &[(&str, &str)] = &[
    ("GPIO17", "GPIO17"),
    ("GPIO18", "GPIO18"),
    ("GPIO22", "GPIO22"),
    ("GPIO27", "GPIO27"),
];

fn build_catalog() -> Vec<BlockDefinition> {
    use BlockCategory::*;
    use BlockShapeKind::*;
    use ConnectionKind::OutputValue;
    use ValueCheck as V;

    vec![
        // ── Events (4) ───────────────────────────────────────────────────────
        make_def(
            "event_when_start",
            Events,
            Hat,
            "when started",
            "当启动时",
            "Runs the attached stack when execution starts.",
            "程序启动时执行下方积木栈。",
            vec![lbl("when started", "当启动时")],
            vec![],
            vec![inline(vec![rf(0)])],
            MutatorState::None,
        ),
        make_def(
            "event_every_seconds",
            Events,
            Hat,
            "every N seconds",
            "每 N 秒",
            "Runs periodically at the specified interval.",
            "按指定秒数间隔周期触发。",
            vec![
                lbl("every", "每"),
                num_field("SECONDS", 1.0, Some(0.1), Some(3600.0), Some(0.1)),
                lbl("seconds", "秒"),
            ],
            vec![],
            vec![inline(vec![rf(0), rf(1), rf(2)])],
            MutatorState::None,
        ),
        make_def(
            "event_on_gpio_trigger",
            Events,
            Hat,
            "when GPIO trigger",
            "当 GPIO 触发",
            "Runs when the selected GPIO pin changes edge or level.",
            "当指定 GPIO 引脚电平触发时运行。",
            vec![
                lbl("when GPIO", "当 GPIO"),
                drop_field("PIN", "GPIO17", PIN_OPTIONS),
                lbl("is", "为"),
                drop_field(
                    "EDGE",
                    "RISING",
                    &[
                        ("RISING", "rising"),
                        ("FALLING", "falling"),
                        ("HIGH", "HIGH"),
                        ("LOW", "LOW"),
                    ],
                ),
            ],
            vec![],
            vec![inline(vec![rf(0), rf(1), rf(2), rf(3)])],
            MutatorState::None,
        ),
        make_def(
            "event_broadcast",
            Events,
            Statement,
            "broadcast",
            "广播事件",
            "Broadcasts a named event message.",
            "广播一个命名事件消息。",
            vec![lbl("broadcast", "广播"), text_field("EVENT", "alert")],
            vec![],
            vec![inline(vec![rf(0), rf(1)])],
            MutatorState::None,
        ),
        // ── Logic (6) ────────────────────────────────────────────────────────
        make_def(
            "controls_if",
            Logic,
            Statement,
            "if / do",
            "如果 / 执行",
            "Conditional branch with optional else-if and else clauses.",
            "条件分支，支持通过 Mutator 添加否则如果与否则。",
            vec![
                lbl("if", "如果"),
                lbl("then", "那么"),
                lbl("else if", "否则如果"),
            ],
            vec![val_in("IF0", V::Boolean, None), stmt_in("DO0")],
            vec![inline(vec![rf(0), rv("IF0"), rf(1)]), mouth("DO0", "do", "执行")],
            MutatorState::IfMutator {
                else_if_count: 0,
                has_else: false,
            },
        ),
        make_def(
            "logic_compare",
            Logic,
            Boolean,
            "compare",
            "比较",
            "Compares two values and returns a boolean.",
            "比较两个值并返回布尔结果。",
            vec![drop_field(
                "OP",
                "EQ",
                &[
                    ("EQ", "="),
                    ("NEQ", "≠"),
                    ("LT", "<"),
                    ("LTE", "≤"),
                    ("GT", ">"),
                    ("GTE", "≥"),
                ],
            )],
            vec![
                OutputValue(V::Boolean),
                val_in("A", V::Any, None),
                val_in("B", V::Any, None),
            ],
            vec![inline(vec![rv("A"), rf(0), rv("B")])],
            MutatorState::None,
        ),
        make_def(
            "logic_operation",
            Logic,
            Boolean,
            "and / or",
            "且 / 或",
            "Combines two boolean expressions with AND or OR.",
            "用逻辑与或逻辑或连接两个布尔值。",
            vec![drop_field("OP", "AND", &[("AND", "and"), ("OR", "or")])],
            vec![
                OutputValue(V::Boolean),
                val_in("A", V::Boolean, None),
                val_in("B", V::Boolean, None),
            ],
            vec![inline(vec![rv("A"), rf(0), rv("B")])],
            MutatorState::None,
        ),
        make_def(
            "logic_negate",
            Logic,
            Boolean,
            "not",
            "非",
            "Negates a boolean value.",
            "对布尔值取反。",
            vec![lbl("not", "非")],
            vec![OutputValue(V::Boolean), val_in("BOOL", V::Boolean, None)],
            vec![inline(vec![rf(0), rv("BOOL")])],
            MutatorState::None,
        ),
        make_def(
            "logic_boolean",
            Logic,
            Boolean,
            "true / false",
            "真 / 假",
            "Boolean literal value.",
            "布尔常量。",
            vec![drop_field("BOOL", "TRUE", &[("TRUE", "true"), ("FALSE", "false")])],
            vec![OutputValue(V::Boolean)],
            vec![inline(vec![rf(0)])],
            MutatorState::None,
        ),
        make_def(
            "logic_ternary",
            Logic,
            Value,
            "ternary",
            "三元表达式",
            "Returns THEN when condition is true, otherwise ELSE.",
            "条件为真返回前者，否则返回后者。",
            vec![
                lbl("test", "条件"),
                lbl("if true", "为真"),
                lbl("if false", "为假"),
            ],
            vec![
                OutputValue(V::Any),
                val_in("IF", V::Boolean, None),
                val_in("THEN", V::Any, None),
                val_in("ELSE", V::Any, None),
            ],
            vec![inline(vec![rf(0), rv("IF"), rf(1), rv("THEN"), rf(2), rv("ELSE")])],
            MutatorState::None,
        ),
        // ── Loops (5) ────────────────────────────────────────────────────────
        make_def(
            "controls_repeat_ext",
            Loops,
            Statement,
            "repeat N times",
            "重复 N 次",
            "Repeats the inner statements a fixed number of times.",
            "固定次数重复执行内部语句。",
            vec![lbl("repeat", "重复"), lbl("times", "次")],
            vec![
                val_in("TIMES", V::Number, Some(("math_number", "10"))),
                stmt_in("DO"),
            ],
            vec![
                inline(vec![rf(0), rv("TIMES"), rf(1)]),
                mouth("DO", "do", "执行"),
            ],
            MutatorState::None,
        ),
        make_def(
            "controls_whileUntil",
            Loops,
            Statement,
            "while / until",
            "当 / 直到循环",
            "Repeats while or until the condition holds.",
            "当条件为真或直到条件为真时重复执行。",
            vec![
                lbl("repeat", "循环"),
                drop_field("MODE", "WHILE", &[("WHILE", "while"), ("UNTIL", "until")]),
            ],
            vec![val_in("BOOL", V::Boolean, None), stmt_in("DO")],
            vec![
                inline(vec![rf(0), rf(1), rv("BOOL")]),
                mouth("DO", "do", "执行"),
            ],
            MutatorState::None,
        ),
        make_def(
            "controls_for",
            Loops,
            Statement,
            "count with",
            "计数循环",
            "Counts a loop variable from start to end by step.",
            "从起点按步长计数到终点。",
            vec![
                lbl("count with", "计数"),
                var_field("VAR", "i"),
                lbl("from", "从"),
                lbl("to", "到"),
                lbl("by", "步长"),
            ],
            vec![
                val_in("FROM", V::Number, Some(("math_number", "1"))),
                val_in("TO", V::Number, Some(("math_number", "10"))),
                val_in("BY", V::Number, Some(("math_number", "1"))),
                stmt_in("DO"),
            ],
            vec![
                inline(vec![rf(0), rf(1), rf(2), rv("FROM"), rf(3), rv("TO"), rf(4), rv("BY")]),
                mouth("DO", "do", "执行"),
            ],
            MutatorState::None,
        ),
        make_def(
            "controls_forEach",
            Loops,
            Statement,
            "for each item",
            "遍历列表",
            "Iterates over each element in a list.",
            "遍历列表中的每个元素。",
            vec![
                lbl("for each", "遍历"),
                var_field("VAR", "item"),
                lbl("in list", "于列表"),
            ],
            vec![val_in("LIST", V::List, None), stmt_in("DO")],
            vec![
                inline(vec![rf(0), rf(1), rf(2), rv("LIST")]),
                mouth("DO", "do", "执行"),
            ],
            MutatorState::None,
        ),
        make_def(
            "controls_flow_statements",
            Loops,
            Terminal,
            "break / continue",
            "跳出 / 继续",
            "Breaks out of or continues the enclosing loop.",
            "跳出当前循环或跳过本次迭代。",
            vec![
                drop_field(
                    "FLOW",
                    "BREAK",
                    &[("BREAK", "break out"), ("CONTINUE", "continue")],
                ),
                lbl("of loop", "循环"),
            ],
            vec![],
            vec![inline(vec![rf(0), rf(1)])],
            MutatorState::None,
        ),
        // ── Math (7) ─────────────────────────────────────────────────────────
        make_def(
            "math_number",
            Math,
            Value,
            "number",
            "数字",
            "Numeric literal value.",
            "数值常量。",
            vec![num_field("NUM", 0.0, None, None, None)],
            vec![OutputValue(V::Number)],
            vec![inline(vec![rf(0)])],
            MutatorState::None,
        ),
        make_def(
            "math_arithmetic",
            Math,
            Value,
            "arithmetic",
            "四则运算",
            "Performs addition, subtraction, multiplication, division, or power.",
            "执行加减乘除与幂运算。",
            vec![drop_field(
                "OP",
                "ADD",
                &[
                    ("ADD", "+"),
                    ("MINUS", "−"),
                    ("MULTIPLY", "×"),
                    ("DIVIDE", "÷"),
                    ("POWER", "^"),
                ],
            )],
            vec![
                OutputValue(V::Number),
                val_in("A", V::Number, Some(("math_number", "1"))),
                val_in("B", V::Number, Some(("math_number", "1"))),
            ],
            vec![inline(vec![rv("A"), rf(0), rv("B")])],
            MutatorState::None,
        ),
        make_def(
            "math_single",
            Math,
            Value,
            "math single",
            "单目数学",
            "Applies sqrt, abs, negate, round, sin, or cos.",
            "执行平方根、绝对值、取负、四舍五入、正弦与余弦。",
            vec![drop_field(
                "OP",
                "ROOT",
                &[
                    ("ROOT", "sqrt"),
                    ("ABS", "abs"),
                    ("NEG", "−"),
                    ("ROUND", "round"),
                    ("SIN", "sin"),
                    ("COS", "cos"),
                ],
            )],
            vec![
                OutputValue(V::Number),
                val_in("NUM", V::Number, Some(("math_number", "9"))),
            ],
            vec![inline(vec![rf(0), rv("NUM")])],
            MutatorState::None,
        ),
        make_def(
            "math_modulo",
            Math,
            Value,
            "modulo",
            "取余",
            "Returns the remainder of dividing two numbers.",
            "返回两数相除的余数。",
            vec![lbl("remainder of", "余数"), lbl("÷", "÷")],
            vec![
                OutputValue(V::Number),
                val_in("DIVIDEND", V::Number, Some(("math_number", "64"))),
                val_in("DIVISOR", V::Number, Some(("math_number", "10"))),
            ],
            vec![inline(vec![rf(0), rv("DIVIDEND"), rf(1), rv("DIVISOR")])],
            MutatorState::None,
        ),
        make_def(
            "math_constrain",
            Math,
            Value,
            "constrain",
            "限制范围",
            "Clamps a number between low and high bounds.",
            "将数值限制在上下界之间。",
            vec![
                lbl("constrain", "限制"),
                lbl("low", "最小"),
                lbl("high", "最大"),
            ],
            vec![
                OutputValue(V::Number),
                val_in("VALUE", V::Number, Some(("math_number", "50"))),
                val_in("LOW", V::Number, Some(("math_number", "0"))),
                val_in("HIGH", V::Number, Some(("math_number", "100"))),
            ],
            vec![inline(vec![rf(0), rv("VALUE"), rf(1), rv("LOW"), rf(2), rv("HIGH")])],
            MutatorState::None,
        ),
        make_def(
            "math_random_int",
            Math,
            Value,
            "random integer",
            "随机整数",
            "Returns a deterministic pseudo-random integer in [from, to].",
            "返回区间内的确定性伪随机整数。",
            vec![lbl("random int from", "随机整数"), lbl("to", "到")],
            vec![
                OutputValue(V::Number),
                val_in("FROM", V::Number, Some(("math_number", "1"))),
                val_in("TO", V::Number, Some(("math_number", "100"))),
            ],
            vec![inline(vec![rf(0), rv("FROM"), rf(1), rv("TO")])],
            MutatorState::None,
        ),
        make_def(
            "colour_picker",
            Math,
            Value,
            "colour",
            "颜色",
            "Color swatch literal value.",
            "颜色常量。",
            vec![colour_field("COLOUR", "#1677FF")],
            vec![OutputValue(V::Colour)],
            vec![inline(vec![rf(0)])],
            MutatorState::None,
        ),
        // ── Text (5) ─────────────────────────────────────────────────────────
        make_def(
            "text_literal",
            Text,
            Value,
            "text",
            "文本",
            "Text string literal value.",
            "字符串常量。",
            vec![text_field("TEXT", "")],
            vec![OutputValue(V::String)],
            vec![inline(vec![rf(0)])],
            MutatorState::None,
        ),
        make_def(
            "text_join",
            Text,
            Value,
            "join text",
            "拼接文本",
            "Concatenates any number of items into one string.",
            "将任意数量的值拼接为字符串。",
            vec![lbl("join", "拼接")],
            vec![OutputValue(V::String)],
            vec![inline(vec![rf(0), rv("ADD0"), rv("ADD1")])],
            MutatorState::TextJoinMutator { item_count: 2 },
        ),
        make_def(
            "text_length",
            Text,
            Value,
            "text length",
            "文本长度",
            "Returns the number of characters in text.",
            "返回字符串的字符长度。",
            vec![lbl("length of", "长度")],
            vec![
                OutputValue(V::Number),
                val_in("VALUE", V::String, Some(("text_literal", "abc"))),
            ],
            vec![inline(vec![rf(0), rv("VALUE")])],
            MutatorState::None,
        ),
        make_def(
            "text_changeCase",
            Text,
            Value,
            "change case",
            "大小写转换",
            "Converts text to upper, lower, or title case.",
            "将文本转为大写、小写或首字母大写。",
            vec![
                lbl("to", "转"),
                drop_field(
                    "CASE",
                    "UPPERCASE",
                    &[
                        ("UPPERCASE", "UPPER CASE"),
                        ("LOWERCASE", "lower case"),
                        ("TITLECASE", "Title Case"),
                    ],
                ),
            ],
            vec![
                OutputValue(V::String),
                val_in("TEXT", V::String, Some(("text_literal", "hello"))),
            ],
            vec![inline(vec![rf(0), rf(1), rv("TEXT")])],
            MutatorState::None,
        ),
        make_def(
            "text_print",
            Text,
            Statement,
            "print",
            "打印",
            "Writes a value to the virtual console log.",
            "向虚拟控制台打印一个值。",
            vec![lbl("print", "打印")],
            vec![val_in("TEXT", V::Any, Some(("text_literal", "hello")))],
            vec![inline(vec![rf(0), rv("TEXT")])],
            MutatorState::None,
        ),
        // ── Lists (4) ────────────────────────────────────────────────────────
        make_def(
            "lists_create_with",
            Lists,
            Value,
            "create list",
            "创建列表",
            "Creates a list containing the connected items.",
            "创建包含已连接元素的列表。",
            vec![lbl("list", "列表")],
            vec![OutputValue(V::List)],
            vec![inline(vec![rf(0), rv("ADD0"), rv("ADD1"), rv("ADD2")])],
            MutatorState::ListCreateMutator { item_count: 3 },
        ),
        make_def(
            "lists_length",
            Lists,
            Value,
            "list length",
            "列表长度",
            "Returns the element count of a list.",
            "返回列表的元素数量。",
            vec![lbl("length of", "列表长度")],
            vec![OutputValue(V::Number), val_in("VALUE", V::List, None)],
            vec![inline(vec![rf(0), rv("VALUE")])],
            MutatorState::None,
        ),
        make_def(
            "lists_getIndex",
            Lists,
            Value,
            "get item",
            "取列表项",
            "Gets an element at the given index from a list.",
            "按索引读取列表中的元素。",
            vec![lbl("in list", "列表"), lbl("get #", "取索引")],
            vec![
                OutputValue(V::Any),
                val_in("VALUE", V::List, None),
                val_in("AT", V::Number, Some(("math_number", "0"))),
            ],
            vec![inline(vec![rf(0), rv("VALUE"), rf(1), rv("AT")])],
            MutatorState::None,
        ),
        make_def(
            "lists_append",
            Lists,
            Statement,
            "append item",
            "追加列表项",
            "Appends a value to the end of a list.",
            "将元素追加到列表末尾。",
            vec![lbl("append", "追加到"), lbl("item", "元素")],
            vec![
                val_in("LIST", V::List, None),
                val_in("ITEM", V::Any, Some(("math_number", "0"))),
            ],
            vec![inline(vec![rf(0), rv("LIST"), rf(1), rv("ITEM")])],
            MutatorState::None,
        ),
        // ── Variables (3) ────────────────────────────────────────────────────
        make_def(
            "variables_get",
            Variables,
            Value,
            "get variable",
            "读取变量",
            "Reads the value of a variable.",
            "读取指定变量的当前值。",
            vec![var_field("VAR", "item")],
            vec![OutputValue(V::Any)],
            vec![inline(vec![rf(0)])],
            MutatorState::None,
        ),
        make_def(
            "variables_set",
            Variables,
            Statement,
            "set variable",
            "设置变量",
            "Assigns a value to a variable.",
            "为指定变量赋值。",
            vec![lbl("set", "设置"), var_field("VAR", "item"), lbl("to", "为")],
            vec![val_in("VALUE", V::Any, Some(("math_number", "0")))],
            vec![inline(vec![rf(0), rf(1), rf(2), rv("VALUE")])],
            MutatorState::None,
        ),
        make_def(
            "math_change",
            Variables,
            Statement,
            "change variable",
            "增减变量",
            "Adds a delta to a numeric variable.",
            "将数值变量增加指定增量。",
            vec![
                lbl("change", "增减"),
                var_field("VAR", "item"),
                lbl("by", "增量"),
            ],
            vec![val_in("DELTA", V::Number, Some(("math_number", "1")))],
            vec![inline(vec![rf(0), rf(1), rf(2), rv("DELTA")])],
            MutatorState::None,
        ),
        // ── Functions (4) ────────────────────────────────────────────────────
        make_def(
            "procedures_defnoreturn",
            Functions,
            Hat,
            "define procedure",
            "定义过程",
            "Defines a reusable procedure without a return value.",
            "定义一个无返回值的可复用过程。",
            vec![
                lbl("to", "定义"),
                text_field("NAME", "do_something"),
                lbl("with", "参数"),
            ],
            vec![stmt_in("STACK")],
            vec![
                inline(vec![rf(0), rf(1)]),
                mouth("STACK", "do", "执行"),
            ],
            MutatorState::ProcedureMutator { params: Vec::new() },
        ),
        make_def(
            "procedures_defreturn",
            Functions,
            Hat,
            "define function",
            "定义函数",
            "Defines a reusable function that returns a value.",
            "定义一个带返回值的可复用函数。",
            vec![
                lbl("to", "定义"),
                text_field("NAME", "compute"),
                lbl("return", "返回"),
                lbl("with", "参数"),
            ],
            vec![stmt_in("STACK"), val_in("RETURN", V::Any, None)],
            vec![
                inline(vec![rf(0), rf(1)]),
                mouth("STACK", "do", "执行"),
                inline(vec![rf(2), rv("RETURN")]),
            ],
            MutatorState::ProcedureMutator { params: Vec::new() },
        ),
        make_def(
            "procedures_callnoreturn",
            Functions,
            Statement,
            "call procedure",
            "调用过程",
            "Calls a named procedure with arguments.",
            "带参数调用指定过程。",
            vec![lbl("call", "调用"), text_field("NAME", "do_something")],
            vec![],
            vec![inline(vec![rf(0), rf(1)])],
            MutatorState::ProcedureMutator { params: Vec::new() },
        ),
        make_def(
            "procedures_callreturn",
            Functions,
            Value,
            "call function",
            "调用函数",
            "Calls a named function and returns its result.",
            "带参数调用指定函数并返回结果。",
            vec![lbl("call", "调用"), text_field("NAME", "compute")],
            vec![OutputValue(V::Any)],
            vec![inline(vec![rf(0), rf(1)])],
            MutatorState::ProcedureMutator { params: Vec::new() },
        ),
        // ── Hardware / IoT (7) ───────────────────────────────────────────────
        make_def(
            "hw_gpio_read",
            Hardware,
            Value,
            "read GPIO",
            "读取 GPIO",
            "Reads a digital input pin state.",
            "读取数字 GPIO 引脚状态。",
            vec![
                lbl("read GPIO", "读取 GPIO"),
                drop_field("PIN", "GPIO17", PIN_OPTIONS),
            ],
            vec![OutputValue(V::Boolean)],
            vec![inline(vec![rf(0), rf(1)])],
            MutatorState::None,
        ),
        make_def(
            "hw_gpio_write",
            Hardware,
            Statement,
            "write GPIO",
            "写入 GPIO",
            "Sets a digital GPIO pin to HIGH or LOW.",
            "将数字 GPIO 引脚设为高或低电平。",
            vec![
                lbl("set GPIO", "设置 GPIO"),
                drop_field("PIN", "GPIO27", PIN_OPTIONS),
                lbl("to", "为"),
                drop_field("STATE", "HIGH", &[("HIGH", "HIGH"), ("LOW", "LOW")]),
            ],
            vec![],
            vec![inline(vec![rf(0), rf(1), rf(2), rf(3)])],
            MutatorState::None,
        ),
        make_def(
            "hw_read_sensor",
            Hardware,
            Value,
            "read sensor",
            "读取传感器",
            "Reads an analog/environmental sensor value.",
            "读取环境或模拟传感器数值。",
            vec![
                lbl("read sensor", "读取传感器"),
                drop_field(
                    "SENSOR",
                    "TEMP_C",
                    &[
                        ("TEMP_C", "TEMP_C"),
                        ("HUMIDITY_PCT", "HUMIDITY_PCT"),
                        ("LUX", "LUX"),
                        ("PRESSURE_HPA", "PRESSURE_HPA"),
                    ],
                ),
            ],
            vec![OutputValue(V::Number)],
            vec![inline(vec![rf(0), rf(1)])],
            MutatorState::None,
        ),
        make_def(
            "hw_set_pwm",
            Hardware,
            Statement,
            "set PWM",
            "设置 PWM",
            "Sets a pin PWM duty cycle percentage (0..100).",
            "设置指定引脚 PWM 占空比（0..100%）。",
            vec![
                lbl("set PWM", "设置 PWM"),
                drop_field("PIN", "GPIO18", PIN_OPTIONS),
                lbl("duty %", "占空比 %"),
            ],
            vec![val_in("DUTY", V::Number, Some(("math_number", "50")))],
            vec![inline(vec![rf(0), rf(1), rf(2), rv("DUTY")])],
            MutatorState::None,
        ),
        make_def(
            "hw_set_led",
            Hardware,
            Statement,
            "set LED",
            "设置 LED",
            "Controls a virtual status LED power and color.",
            "控制虚拟状态 LED 开关与颜色。",
            vec![
                lbl("set LED", "设置 LED"),
                drop_field(
                    "LED",
                    "STATUS_LED",
                    &[
                        ("STATUS_LED", "STATUS_LED"),
                        ("ALARM_LED", "ALARM_LED"),
                        ("HEARTBEAT_LED", "HEARTBEAT_LED"),
                    ],
                ),
                lbl("on", "开关"),
                check_field("ON", true),
                lbl("color", "颜色"),
                colour_field("COLOUR", "#52C41A"),
            ],
            vec![],
            vec![inline(vec![rf(0), rf(1), rf(2), rf(3), rf(4), rf(5)])],
            MutatorState::None,
        ),
        make_def(
            "hw_sleep_ms",
            Hardware,
            Statement,
            "sleep ms",
            "延时毫秒",
            "Logs a deterministic delay in milliseconds without blocking.",
            "确定性记录毫秒延时而不阻塞界面。",
            vec![lbl("sleep", "延时"), lbl("ms", "毫秒")],
            vec![val_in("MS", V::Number, Some(("math_number", "500")))],
            vec![inline(vec![rf(0), rv("MS"), rf(1)])],
            MutatorState::None,
        ),
        make_def(
            "hw_send_telemetry",
            Hardware,
            Statement,
            "send telemetry",
            "上报遥测",
            "Appends a key/value metric sample to hardware telemetry.",
            "向虚拟硬件遥测缓冲区追加一条键值数据。",
            vec![lbl("send telemetry", "上报遥测"), lbl("=", "=")],
            vec![
                val_in("KEY", V::String, Some(("text_literal", "temp_c"))),
                val_in("VALUE", V::Any, Some(("math_number", "0"))),
            ],
            vec![inline(vec![rf(0), rv("KEY"), rf(1), rv("VALUE")])],
            MutatorState::None,
        ),
    ]
}

// ── Preset Builders ──────────────────────────────────────────────────────────

fn mk(ws: &mut BlockWorkspace, kind: &str, x: f32, y: f32) -> String {
    ws.create_block(kind, x, y)
        .unwrap_or_else(|| panic!("preset references unknown block kind `{kind}`"))
}

fn set_shadow_num(ws: &mut BlockWorkspace, parent: &str, slot: &str, val: f64) {
    if let Some(sh) = ws.get(parent).and_then(|b| b.shadow_inputs.get(slot).cloned()) {
        ws.set_field_number(&sh, "NUM", val);
    }
}

fn set_shadow_text(ws: &mut BlockWorkspace, parent: &str, slot: &str, val: &str) {
    if let Some(sh) = ws.get(parent).and_then(|b| b.shadow_inputs.get(slot).cloned()) {
        ws.set_field_text(&sh, "TEXT", val);
    }
}

fn mk_var(ws: &mut BlockWorkspace, name: &str) -> String {
    let id = mk(ws, "variables_get", 0.0, 0.0);
    ws.set_field_variable(&id, "VAR", name);
    id
}

fn mk_num(ws: &mut BlockWorkspace, val: f64) -> String {
    let id = mk(ws, "math_number", 0.0, 0.0);
    ws.set_field_number(&id, "NUM", val);
    id
}

fn mk_text(ws: &mut BlockWorkspace, val: &str) -> String {
    let id = mk(ws, "text_literal", 0.0, 0.0);
    ws.set_field_text(&id, "TEXT", val);
    id
}

fn mk_colour(ws: &mut BlockWorkspace, hex: &str) -> String {
    let id = mk(ws, "colour_picker", 0.0, 0.0);
    ws.set_field_colour(&id, "COLOUR", hex);
    id
}

fn mk_compare(ws: &mut BlockWorkspace, op: &str, var: &str, rhs: f64) -> String {
    let cmp = mk(ws, "logic_compare", 0.0, 0.0);
    ws.set_field_dropdown(&cmp, "OP", op);
    let lhs = mk_var(ws, var);
    let r = mk_num(ws, rhs);
    ws.connect_value(&cmp, "A", &lhs);
    ws.connect_value(&cmp, "B", &r);
    cmp
}

fn chain_all(ws: &mut BlockWorkspace, ids: &[String]) {
    for pair in ids.windows(2) {
        ws.connect_next(&pair[0], &pair[1]);
    }
}

fn mk_led_step(ws: &mut BlockWorkspace, led: &str, on: bool, hex: &str) -> String {
    let id = mk(ws, "hw_set_led", 0.0, 0.0);
    ws.set_field_dropdown(&id, "LED", led);
    ws.set_field_checkbox(&id, "ON", on);
    ws.set_field_colour(&id, "COLOUR", hex);
    id
}

fn mk_pwm_step(ws: &mut BlockWorkspace, pin: &str, duty: f64) -> String {
    let id = mk(ws, "hw_set_pwm", 0.0, 0.0);
    ws.set_field_dropdown(&id, "PIN", pin);
    set_shadow_num(ws, &id, "DUTY", duty);
    id
}

fn mk_gpio_step(ws: &mut BlockWorkspace, pin: &str, state: &str) -> String {
    let id = mk(ws, "hw_gpio_write", 0.0, 0.0);
    ws.set_field_dropdown(&id, "PIN", pin);
    ws.set_field_dropdown(&id, "STATE", state);
    id
}

fn mk_print_text(ws: &mut BlockWorkspace, msg: &str) -> String {
    let id = mk(ws, "text_print", 0.0, 0.0);
    set_shadow_text(ws, &id, "TEXT", msg);
    id
}

pub fn load_preset(preset: BlocklyPreset, is_zh: bool) -> BlockWorkspace {
    match preset {
        BlocklyPreset::SmartTempController => build_smart_temp(is_zh),
        BlocklyPreset::FibonacciAlgorithm => build_fibonacci(),
        BlocklyPreset::FunctionPipeline => build_function_pipeline(),
        BlocklyPreset::InteractivePlayground => build_playground(is_zh),
        BlocklyPreset::EmptyWorkspace => BlockWorkspace::new(),
    }
}

fn build_smart_temp(is_zh: bool) -> BlockWorkspace {
    let mut ws = BlockWorkspace::new();
    let start = mk(&mut ws, "event_when_start", 36.0, 32.0);

    let set_temp = mk(&mut ws, "variables_set", 0.0, 0.0);
    ws.set_field_variable(&set_temp, "VAR", "temp");
    let read_temp = mk(&mut ws, "hw_read_sensor", 0.0, 0.0);
    ws.set_field_dropdown(&read_temp, "SENSOR", "TEMP_C");
    ws.connect_value(&set_temp, "VALUE", &read_temp);

    let set_hum = mk(&mut ws, "variables_set", 0.0, 0.0);
    ws.set_field_variable(&set_hum, "VAR", "humidity");
    let read_hum = mk(&mut ws, "hw_read_sensor", 0.0, 0.0);
    ws.set_field_dropdown(&read_hum, "SENSOR", "HUMIDITY_PCT");
    ws.connect_value(&set_hum, "VALUE", &read_hum);

    let if_blk = mk(&mut ws, "controls_if", 0.0, 0.0);
    ws.mutate_block(&if_blk, super::model::MutatorAction::AddElseIf);
    ws.mutate_block(&if_blk, super::model::MutatorAction::ToggleElse);

    // Branch 0: temp > 30
    let cond0 = mk_compare(&mut ws, "GT", "temp", 30.0);
    ws.connect_value(&if_blk, "IF0", &cond0);
    let b0_pwm = mk_pwm_step(&mut ws, "GPIO18", 90.0);
    let b0_gpio = mk_gpio_step(&mut ws, "GPIO27", "HIGH");
    let b0_led = mk_led_step(&mut ws, "STATUS_LED", true, "#FF4D4F");
    let b0_tel = mk(&mut ws, "hw_send_telemetry", 0.0, 0.0);
    set_shadow_text(&mut ws, &b0_tel, "KEY", "temp_c");
    let temp_ref = mk_var(&mut ws, "temp");
    ws.connect_value(&b0_tel, "VALUE", &temp_ref);
    let b0_print = mk_print_text(
        &mut ws,
        if is_zh { "风扇高档: 过热" } else { "Fan HIGH: overheat" },
    );
    let do0_chain = [b0_pwm, b0_gpio, b0_led, b0_tel, b0_print];
    chain_all(&mut ws, &do0_chain);
    ws.connect_statement(&if_blk, "DO0", &do0_chain[0]);

    // Branch 1: temp >= 24
    let cond1 = mk_compare(&mut ws, "GTE", "temp", 24.0);
    ws.connect_value(&if_blk, "IF1", &cond1);
    let b1_pwm = mk_pwm_step(&mut ws, "GPIO18", 45.0);
    let b1_gpio = mk_gpio_step(&mut ws, "GPIO27", "HIGH");
    let b1_led = mk_led_step(&mut ws, "STATUS_LED", true, "#FAAD14");
    let b1_print = mk_print_text(
        &mut ws,
        if is_zh { "风扇中档: 偏暖" } else { "Fan MED: warm" },
    );
    let do1_chain = [b1_pwm, b1_gpio, b1_led, b1_print];
    chain_all(&mut ws, &do1_chain);
    ws.connect_statement(&if_blk, "DO1", &do1_chain[0]);

    // ELSE branch
    let be_pwm = mk_pwm_step(&mut ws, "GPIO18", 0.0);
    let be_gpio = mk_gpio_step(&mut ws, "GPIO27", "LOW");
    let be_led = mk_led_step(&mut ws, "STATUS_LED", false, "#52C41A");
    let be_print = mk_print_text(
        &mut ws,
        if is_zh { "风扇关闭: 舒适" } else { "Fan OFF: optimal" },
    );
    let else_chain = [be_pwm, be_gpio, be_led, be_print];
    chain_all(&mut ws, &else_chain);
    ws.connect_statement(&if_blk, "ELSE", &else_chain[0]);

    chain_all(&mut ws, &[start, set_temp, set_hum, if_blk]);
    ws
}

fn build_fibonacci() -> BlockWorkspace {
    let mut ws = BlockWorkspace::new();
    let start = mk(&mut ws, "event_when_start", 36.0, 32.0);

    let set_a = mk(&mut ws, "variables_set", 0.0, 0.0);
    ws.set_field_variable(&set_a, "VAR", "a");
    set_shadow_num(&mut ws, &set_a, "VALUE", 0.0);

    let set_b = mk(&mut ws, "variables_set", 0.0, 0.0);
    ws.set_field_variable(&set_b, "VAR", "b");
    set_shadow_num(&mut ws, &set_b, "VALUE", 1.0);

    let set_seq = mk(&mut ws, "variables_set", 0.0, 0.0);
    ws.set_field_variable(&set_seq, "VAR", "seq");
    let empty_list = mk(&mut ws, "lists_create_with", 0.0, 0.0);
    for _ in 0..3 {
        ws.mutate_block(&empty_list, super::model::MutatorAction::RemoveItem);
    }
    ws.connect_value(&set_seq, "VALUE", &empty_list);

    let repeat = mk(&mut ws, "controls_repeat_ext", 0.0, 0.0);
    set_shadow_num(&mut ws, &repeat, "TIMES", 8.0);

    let append = mk(&mut ws, "lists_append", 0.0, 0.0);
    let seq_ref = mk_var(&mut ws, "seq");
    let a_ref1 = mk_var(&mut ws, "a");
    ws.connect_value(&append, "LIST", &seq_ref);
    ws.connect_value(&append, "ITEM", &a_ref1);

    let set_next = mk(&mut ws, "variables_set", 0.0, 0.0);
    ws.set_field_variable(&set_next, "VAR", "next_val");
    let sum = mk(&mut ws, "math_arithmetic", 0.0, 0.0);
    ws.set_field_dropdown(&sum, "OP", "ADD");
    let a_ref2 = mk_var(&mut ws, "a");
    let b_ref1 = mk_var(&mut ws, "b");
    ws.connect_value(&sum, "A", &a_ref2);
    ws.connect_value(&sum, "B", &b_ref1);
    ws.connect_value(&set_next, "VALUE", &sum);

    let update_a = mk(&mut ws, "variables_set", 0.0, 0.0);
    ws.set_field_variable(&update_a, "VAR", "a");
    let b_ref2 = mk_var(&mut ws, "b");
    ws.connect_value(&update_a, "VALUE", &b_ref2);

    let update_b = mk(&mut ws, "variables_set", 0.0, 0.0);
    ws.set_field_variable(&update_b, "VAR", "b");
    let next_ref = mk_var(&mut ws, "next_val");
    ws.connect_value(&update_b, "VALUE", &next_ref);

    let body = [append, set_next, update_a, update_b];
    chain_all(&mut ws, &body);
    ws.connect_statement(&repeat, "DO", &body[0]);

    let print_seq = mk(&mut ws, "text_print", 0.0, 0.0);
    let seq_ref_out = mk_var(&mut ws, "seq");
    ws.connect_value(&print_seq, "TEXT", &seq_ref_out);

    chain_all(&mut ws, &[start, set_a, set_b, set_seq, repeat, print_seq]);
    ws
}

fn build_function_pipeline() -> BlockWorkspace {
    let mut ws = BlockWorkspace::new();

    // Stack 1: function clamp_scale(val) -> constrain((val * 2) + 5, 0, 100)
    let def_fn = mk(&mut ws, "procedures_defreturn", 36.0, 32.0);
    ws.set_field_text(&def_fn, "NAME", "clamp_scale");
    ws.mutate_block(
        &def_fn,
        super::model::MutatorAction::AddParam("val".to_owned()),
    );

    let mul = mk(&mut ws, "math_arithmetic", 0.0, 0.0);
    ws.set_field_dropdown(&mul, "OP", "MULTIPLY");
    let val_ref = mk_var(&mut ws, "val");
    ws.connect_value(&mul, "A", &val_ref);
    set_shadow_num(&mut ws, &mul, "B", 2.0);

    let add = mk(&mut ws, "math_arithmetic", 0.0, 0.0);
    ws.set_field_dropdown(&add, "OP", "ADD");
    ws.connect_value(&add, "A", &mul);
    set_shadow_num(&mut ws, &add, "B", 5.0);

    let clamp = mk(&mut ws, "math_constrain", 0.0, 0.0);
    ws.connect_value(&clamp, "VALUE", &add);
    set_shadow_num(&mut ws, &clamp, "LOW", 0.0);
    set_shadow_num(&mut ws, &clamp, "HIGH", 100.0);
    ws.connect_value(&def_fn, "RETURN", &clamp);

    // Stack 2: when started -> result = clamp_scale(18) -> send_telemetry("scaled", result) -> print(result)
    let start = mk(&mut ws, "event_when_start", 36.0, 210.0);
    let set_res = mk(&mut ws, "variables_set", 0.0, 0.0);
    ws.set_field_variable(&set_res, "VAR", "result");

    let call = mk(&mut ws, "procedures_callreturn", 0.0, 0.0);
    ws.set_field_text(&call, "NAME", "clamp_scale");
    ws.mutate_block(
        &call,
        super::model::MutatorAction::AddParam("val".to_owned()),
    );
    let arg_18 = mk_num(&mut ws, 18.0);
    ws.connect_value(&call, "ARG0", &arg_18);
    ws.connect_value(&set_res, "VALUE", &call);

    let tel = mk(&mut ws, "hw_send_telemetry", 0.0, 0.0);
    set_shadow_text(&mut ws, &tel, "KEY", "scaled");
    let res_ref1 = mk_var(&mut ws, "result");
    ws.connect_value(&tel, "VALUE", &res_ref1);

    let print_res = mk(&mut ws, "text_print", 0.0, 0.0);
    let res_ref2 = mk_var(&mut ws, "result");
    ws.connect_value(&print_res, "TEXT", &res_ref2);

    chain_all(&mut ws, &[start, set_res, tel, print_res]);
    ws
}

fn build_playground(is_zh: bool) -> BlockWorkspace {
    let mut ws = BlockWorkspace::new();
    let start = mk(&mut ws, "event_when_start", 36.0, 32.0);

    // Nested expression: (12 + 8) * (5 - 2)
    let lhs = mk(&mut ws, "math_arithmetic", 0.0, 0.0);
    ws.set_field_dropdown(&lhs, "OP", "ADD");
    set_shadow_num(&mut ws, &lhs, "A", 12.0);
    set_shadow_num(&mut ws, &lhs, "B", 8.0);

    let rhs = mk(&mut ws, "math_arithmetic", 0.0, 0.0);
    ws.set_field_dropdown(&rhs, "OP", "MINUS");
    set_shadow_num(&mut ws, &rhs, "A", 5.0);
    set_shadow_num(&mut ws, &rhs, "B", 2.0);

    let mul = mk(&mut ws, "math_arithmetic", 0.0, 0.0);
    ws.set_field_dropdown(&mul, "OP", "MULTIPLY");
    ws.connect_value(&mul, "A", &lhs);
    ws.connect_value(&mul, "B", &rhs);

    let print_expr = mk(&mut ws, "text_print", 0.0, 0.0);
    ws.connect_value(&print_expr, "TEXT", &mul);

    // text_join with 3 items
    let join = mk(&mut ws, "text_join", 0.0, 0.0);
    ws.mutate_block(&join, super::model::MutatorAction::AddItem);
    let j0 = mk_text(&mut ws, if is_zh { "得分: " } else { "Score: " });
    let j1 = mk_num(&mut ws, 60.0);
    let j2 = mk_text(&mut ws, if is_zh { " 分" } else { " pts" });
    ws.connect_value(&join, "ADD0", &j0);
    ws.connect_value(&join, "ADD1", &j1);
    ws.connect_value(&join, "ADD2", &j2);

    let print_join = mk(&mut ws, "text_print", 0.0, 0.0);
    ws.connect_value(&print_join, "TEXT", &join);

    // lists_create_with 3 colour items
    let set_palette = mk(&mut ws, "variables_set", 0.0, 0.0);
    ws.set_field_variable(&set_palette, "VAR", "palette");
    let list3 = mk(&mut ws, "lists_create_with", 0.0, 0.0);
    let c0 = mk_colour(&mut ws, "#1677FF");
    let c1 = mk_colour(&mut ws, "#52C41A");
    let c2 = mk_colour(&mut ws, "#FF4D4F");
    ws.connect_value(&list3, "ADD0", &c0);
    ws.connect_value(&list3, "ADD1", &c1);
    ws.connect_value(&list3, "ADD2", &c2);
    ws.connect_value(&set_palette, "VALUE", &list3);

    let led = mk_led_step(&mut ws, "STATUS_LED", true, "#52C41A");

    // controls_if with an empty IF0 slot ready for a detached boolean block
    let open_if = mk(&mut ws, "controls_if", 0.0, 0.0);
    let inner_print = mk_print_text(&mut ws, if is_zh { "已吸附!" } else { "Snapped!" });
    ws.connect_statement(&open_if, "DO0", &inner_print);

    chain_all(&mut ws, &[start, print_expr, print_join, set_palette, led, open_if]);

    // 2 detached blocks ready to snap onto empty slots / replace shadows
    let free_bool = mk(&mut ws, "logic_boolean", 420.0, 320.0);
    ws.set_field_dropdown(&free_bool, "BOOL", "TRUE");

    let free_num = mk(&mut ws, "math_number", 420.0, 376.0);
    ws.set_field_number(&free_num, "NUM", 99.0);

    ws
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn catalog_contains_45_unique_definitions_across_9_categories() {
        let cat = block_catalog();
        assert_eq!(cat.len(), 45);
        let unique: BTreeSet<&str> = cat.iter().map(|d| d.kind.as_str()).collect();
        assert_eq!(unique.len(), 45);

        assert_eq!(catalog_by_category(BlockCategory::Events).len(), 4);
        assert_eq!(catalog_by_category(BlockCategory::Logic).len(), 6);
        assert_eq!(catalog_by_category(BlockCategory::Loops).len(), 5);
        assert_eq!(catalog_by_category(BlockCategory::Math).len(), 7);
        assert_eq!(catalog_by_category(BlockCategory::Text).len(), 5);
        assert_eq!(catalog_by_category(BlockCategory::Lists).len(), 4);
        assert_eq!(catalog_by_category(BlockCategory::Variables).len(), 3);
        assert_eq!(catalog_by_category(BlockCategory::Functions).len(), 4);
        assert_eq!(catalog_by_category(BlockCategory::Hardware).len(), 7);

        let expected_kinds = [
            "event_when_start",
            "event_every_seconds",
            "event_on_gpio_trigger",
            "event_broadcast",
            "controls_if",
            "logic_compare",
            "logic_operation",
            "logic_negate",
            "logic_boolean",
            "logic_ternary",
            "controls_repeat_ext",
            "controls_whileUntil",
            "controls_for",
            "controls_forEach",
            "controls_flow_statements",
            "math_number",
            "math_arithmetic",
            "math_single",
            "math_modulo",
            "math_constrain",
            "math_random_int",
            "colour_picker",
            "text_literal",
            "text_join",
            "text_length",
            "text_changeCase",
            "text_print",
            "lists_create_with",
            "lists_length",
            "lists_getIndex",
            "lists_append",
            "variables_get",
            "variables_set",
            "math_change",
            "procedures_defnoreturn",
            "procedures_defreturn",
            "procedures_callnoreturn",
            "procedures_callreturn",
            "hw_gpio_read",
            "hw_gpio_write",
            "hw_read_sensor",
            "hw_set_pwm",
            "hw_set_led",
            "hw_sleep_ms",
            "hw_send_telemetry",
        ];
        for kind in expected_kinds {
            assert!(find_definition(kind).is_some(), "missing definition {kind}");
        }
    }

    #[test]
    fn dropdown_option_ids_match_codegen_and_runtime_contracts() {
        let expect_opts = |kind: &str, field: &str, opts: &[&str]| {
            let def = find_definition(kind).unwrap();
            let actual: Vec<&str> = def
                .default_fields
                .iter()
                .find_map(|f| match f {
                    BlockField::Dropdown { name, options, .. } if name == field => {
                        Some(options.iter().map(|(id, _)| id.as_str()).collect())
                    }
                    _ => None,
                })
                .unwrap();
            assert_eq!(actual, opts, "{kind}.{field}");
        };
        expect_opts("logic_compare", "OP", &["EQ", "NEQ", "LT", "LTE", "GT", "GTE"]);
        expect_opts("logic_operation", "OP", &["AND", "OR"]);
        expect_opts("logic_boolean", "BOOL", &["TRUE", "FALSE"]);
        expect_opts("math_arithmetic", "OP", &["ADD", "MINUS", "MULTIPLY", "DIVIDE", "POWER"]);
        expect_opts("math_single", "OP", &["ROOT", "ABS", "NEG", "ROUND", "SIN", "COS"]);
        expect_opts("controls_whileUntil", "MODE", &["WHILE", "UNTIL"]);
        expect_opts("controls_flow_statements", "FLOW", &["BREAK", "CONTINUE"]);
        expect_opts("text_changeCase", "CASE", &["UPPERCASE", "LOWERCASE", "TITLECASE"]);
        expect_opts("hw_gpio_read", "PIN", &["GPIO17", "GPIO18", "GPIO22", "GPIO27"]);
        expect_opts("hw_gpio_write", "PIN", &["GPIO17", "GPIO18", "GPIO22", "GPIO27"]);
        expect_opts("hw_gpio_write", "STATE", &["HIGH", "LOW"]);
        expect_opts("hw_set_pwm", "PIN", &["GPIO17", "GPIO18", "GPIO22", "GPIO27"]);
        expect_opts("hw_read_sensor", "SENSOR", &["TEMP_C", "HUMIDITY_PCT", "LUX", "PRESSURE_HPA"]);
        expect_opts("hw_set_led", "LED", &["STATUS_LED", "ALARM_LED", "HEARTBEAT_LED"]);
    }

    #[test]
    fn all_five_presets_build_valid_graphs_in_both_locales() {
        for is_zh in [false, true] {
            let empty = load_preset(BlocklyPreset::EmptyWorkspace, is_zh);
            assert_eq!(empty.block_count(), 0);
            assert!(empty.top_blocks.is_empty());

            let smart = load_preset(BlocklyPreset::SmartTempController, is_zh);
            assert_eq!(smart.top_blocks.len(), 1);
            assert!(smart.variables.contains(&"temp".to_owned()));
            assert!(smart.variables.contains(&"humidity".to_owned()));
            let if_blk = smart
                .blocks
                .values()
                .find(|b| b.kind == "controls_if")
                .unwrap();
            assert_eq!(
                if_blk.mutator,
                super::super::model::MutatorState::IfMutator {
                    else_if_count: 1,
                    has_else: true,
                }
            );

            let fib = load_preset(BlocklyPreset::FibonacciAlgorithm, is_zh);
            assert_eq!(fib.top_blocks.len(), 1);
            assert!(fib.variables.contains(&"seq".to_owned()));
            let empty_list = fib
                .blocks
                .values()
                .find(|b| b.kind == "lists_create_with")
                .unwrap();
            assert_eq!(
                empty_list.mutator,
                super::super::model::MutatorState::ListCreateMutator { item_count: 0 }
            );

            let pipe = load_preset(BlocklyPreset::FunctionPipeline, is_zh);
            assert_eq!(pipe.top_blocks.len(), 2);
            assert!(pipe.variables.contains(&"result".to_owned()));
            assert!(pipe.blocks.values().any(|b| b.kind == "procedures_defreturn"));
            assert!(pipe.blocks.values().any(|b| b.kind == "procedures_callreturn"));

            let play = load_preset(BlocklyPreset::InteractivePlayground, is_zh);
            assert_eq!(play.top_blocks.len(), 3); // main stack + 2 detached blocks
            assert!(play.blocks.values().any(|b| b.kind == "text_join"));
            assert!(play.blocks.values().any(|b| b.kind == "lists_create_with"));
            assert!(play.blocks.values().any(|b| b.kind == "hw_set_led"));
        }
    }
}
