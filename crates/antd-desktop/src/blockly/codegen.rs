//! 4-language real-time code generator (`Python`, `JavaScript`, `Rust`, `Lua`).
//!
//! Emits clean, idiomatic source code for all 45 canonical Blockly block kinds with minimal
//! operator-precedence parentheses, mutator support, disabled-block commenting, function
//! definition hoisting, and cycle-safe AST traversal.

use std::collections::BTreeSet;

use super::model::{
    BlockField, BlockInstance, BlockShapeKind, BlockWorkspace, CodeTarget, MutatorState,
};

/// Operator precedence levels (higher binds tighter).
const PREC_TERNARY: u8 = 10;
const PREC_OR: u8 = 20;
const PREC_AND: u8 = 30;
const PREC_COMPARE: u8 = 40;
const PREC_CONCAT: u8 = 45;
const PREC_ADD: u8 = 50;
const PREC_MUL: u8 = 60;
const PREC_UNARY: u8 = 70;
const PREC_POWER: u8 = 80;
const PREC_ATOM: u8 = 100;

/// Maximum recursive traversal depth to guard against malformed cyclic graphs.
const MAX_CODEGEN_DEPTH: usize = 128;

/// Generated expression fragment paired with its outermost operator precedence.
#[derive(Clone, Debug)]
struct ExprCode {
    code: String,
    prec: u8,
}

impl ExprCode {
    fn atom(code: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            prec: PREC_ATOM,
        }
    }

    fn new(code: impl Into<String>, prec: u8) -> Self {
        Self {
            code: code.into(),
            prec,
        }
    }

    /// Wraps `self.code` in parentheses when strictly looser than `parent_prec` (left operand).
    fn wrap_left(&self, parent_prec: u8) -> String {
        if self.prec < parent_prec {
            format!("({})", self.code)
        } else {
            self.code.clone()
        }
    }

    /// Wraps `self.code` in parentheses when looser than or equal to `parent_prec` (right operand
    /// or non-associative operator).
    fn wrap_eq(&self, parent_prec: u8) -> String {
        if self.prec <= parent_prec {
            format!("({})", self.code)
        } else {
            self.code.clone()
        }
    }

    /// Wraps `self.code` for a strictly higher precedence slot (e.g., Rust method receiver).
    fn wrap_tight(&self, parent_prec: u8) -> String {
        if self.prec < parent_prec {
            format!("({})", self.code)
        } else {
            self.code.clone()
        }
    }
}

/// Generates formatted source code for all top-level stacks in `ws` targeting `target`.
///
/// Function definitions (`procedures_defnoreturn` / `procedures_defreturn`) are hoisted ahead of
/// main entry statements so generated files read top-down across Python, JavaScript, Rust, and
/// Lua. Empty workspaces emit a descriptive comment header.
pub fn generate_code(ws: &BlockWorkspace, target: CodeTarget) -> String {
    let mut ctx = CodegenCtx::new(ws, target);
    ctx.generate()
}

struct CodegenCtx<'a> {
    ws: &'a BlockWorkspace,
    target: CodeTarget,
    indent_step: &'static str,
    comment_prefix: &'static str,
    needs_math: bool,
    needs_random: bool,
    needs_time: bool,
    declared_vars: BTreeSet<String>,
    visiting: BTreeSet<String>,
    depth: usize,
}

impl<'a> CodegenCtx<'a> {
    fn new(ws: &'a BlockWorkspace, target: CodeTarget) -> Self {
        let (indent_step, comment_prefix) = match target {
            CodeTarget::Python => ("    ", "# "),
            CodeTarget::JavaScript => ("  ", "// "),
            CodeTarget::Rust => ("    ", "// "),
            CodeTarget::Lua => ("  ", "-- "),
        };
        Self {
            ws,
            target,
            indent_step,
            comment_prefix,
            needs_math: false,
            needs_random: false,
            needs_time: false,
            declared_vars: BTreeSet::new(),
            visiting: BTreeSet::new(),
            depth: 0,
        }
    }

    fn generate(&mut self) -> String {
        let top_ids: Vec<String> = self
            .ws
            .top_blocks
            .iter()
            .filter(|id| {
                self.ws
                    .blocks
                    .get(id.as_str())
                    .is_some_and(|b| !b.is_shadow)
            })
            .cloned()
            .collect();

        if top_ids.is_empty() {
            return format!(
                "{}Blockly Workspace is empty - drag blocks from the toolbox to generate {}.",
                self.comment_prefix,
                self.target.name()
            );
        }

        let mut proc_defs = Vec::new();
        let mut start_hats = Vec::new();
        let mut other_hats = Vec::new();
        let mut loose_stmts = Vec::new();
        let mut loose_exprs = Vec::new();

        for id in &top_ids {
            let Some(block) = self.ws.blocks.get(id.as_str()) else {
                continue;
            };
            match block.kind.as_str() {
                "procedures_defnoreturn" | "procedures_defreturn" => proc_defs.push(id.clone()),
                "event_when_start" => start_hats.push(id.clone()),
                "event_every_seconds" | "event_on_gpio_trigger" => other_hats.push(id.clone()),
                _ if matches!(block.shape, BlockShapeKind::Value | BlockShapeKind::Boolean) => {
                    loose_exprs.push(id.clone());
                }
                _ => loose_stmts.push(id.clone()),
            }
        }

        let mut sections: Vec<String> = Vec::new();

        // 1. Emit procedure definitions first.
        for proc_id in &proc_defs {
            let lines = self.emit_procedure_def(proc_id);
            if !lines.is_empty() {
                sections.push(lines.join("\n"));
            }
        }

        // 2. Emit non-start event handler hats as callback functions.
        for hat_id in &other_hats {
            let lines = self.emit_event_hat(hat_id);
            if !lines.is_empty() {
                sections.push(lines.join("\n"));
            }
        }

        // 3. Emit main entry statements (`event_when_start` stacks, loose statements, loose exprs).
        let mut main_roots: Vec<String> = Vec::new();
        main_roots.extend(start_hats);
        main_roots.extend(loose_stmts);

        let has_main = !main_roots.is_empty() || !loose_exprs.is_empty();
        if has_main {
            let mut main_lines = Vec::new();
            let main_indent = if self.target == CodeTarget::Rust { 1 } else { 0 };
            if self.target == CodeTarget::Rust {
                main_lines.push("fn main() {".to_owned());
            }

            self.declared_vars.clear();
            let pre_decls = self.collect_nested_only_vars(&main_roots);
            for var in &pre_decls {
                if self.declared_vars.insert(var.clone()) {
                    match self.target {
                        CodeTarget::JavaScript => {
                            main_lines.push(format!("{}let {var};", self.indent(main_indent)));
                        }
                        CodeTarget::Rust => {
                            main_lines.push(format!(
                                "{}let mut {var} = 0.0;",
                                self.indent(main_indent)
                            ));
                        }
                        CodeTarget::Lua => {
                            main_lines.push(format!("{}local {var}", self.indent(main_indent)));
                        }
                        CodeTarget::Python => {}
                    }
                }
            }

            for root_id in &main_roots {
                let Some(block) = self.ws.blocks.get(root_id.as_str()) else {
                    continue;
                };
                if block.kind == "event_when_start" {
                    let prefix = self.indent(main_indent);
                    let header = format!("{prefix}{}When Start", self.comment_prefix);
                    main_lines.push(if block.disabled {
                        format!("{header} (disabled)")
                    } else {
                        header
                    });
                    if !block.disabled
                        && let Some(mouth) = self.first_statement_input(block, &["DO", "STACK"])
                    {
                        main_lines.extend(self.emit_chain(Some(mouth), main_indent));
                    }
                    main_lines.extend(self.emit_chain(block.next.as_deref(), main_indent));
                } else {
                    main_lines.extend(self.emit_chain(Some(root_id.as_str()), main_indent));
                }
            }

            for expr_id in &loose_exprs {
                let Some(block) = self.ws.blocks.get(expr_id.as_str()) else {
                    continue;
                };
                let expr = self.emit_expr(expr_id);
                let line = match self.target {
                    CodeTarget::Rust => format!("{}{};", self.indent(main_indent), expr.code),
                    CodeTarget::JavaScript => format!("{}{};", self.indent(main_indent), expr.code),
                    CodeTarget::Python | CodeTarget::Lua => {
                        format!("{}{}", self.indent(main_indent), expr.code)
                    }
                };
                if block.disabled {
                    main_lines.push(self.comment_line(&line));
                } else {
                    main_lines.push(line);
                }
            }

            if self.target == CodeTarget::Rust {
                if main_lines.len() == 1 {
                    main_lines.push(format!("{}// (no statements)", self.indent(1)));
                }
                main_lines.push("}".to_owned());
            }

            sections.push(main_lines.join("\n"));
        }

        let mut header = Vec::new();
        if self.target == CodeTarget::Python {
            if self.needs_math {
                header.push("import math".to_owned());
            }
            if self.needs_random {
                header.push("import random".to_owned());
            }
            if self.needs_time {
                header.push("import time".to_owned());
            }
        }

        let mut out = String::new();
        if !header.is_empty() {
            out.push_str(&header.join("\n"));
            out.push_str("\n\n");
        }
        out.push_str(&sections.join("\n\n"));
        out
    }

    fn indent(&self, level: usize) -> String {
        self.indent_step.repeat(level)
    }

    fn comment_line(&self, line: &str) -> String {
        let trimmed = line.trim_start();
        let leading = &line[..line.len() - trimmed.len()];
        if trimmed.is_empty() {
            line.to_owned()
        } else {
            format!("{leading}{}{trimmed}", self.comment_prefix)
        }
    }

    fn comment_lines(&self, lines: Vec<String>) -> Vec<String> {
        lines.into_iter().map(|l| self.comment_line(&l)).collect()
    }

    fn emit_procedure_def(&mut self, id: &str) -> Vec<String> {
        let Some(block) = self.ws.blocks.get(id) else {
            return Vec::new();
        };
        let is_return = block.kind == "procedures_defreturn";
        let raw_name = field_text(block, &["NAME", "PROC_NAME"]).unwrap_or_else(|| "fn_custom".to_owned());
        let name = sanitize_ident(&raw_name, self.target, "fn_custom");
        let params: Vec<String> = match &block.mutator {
            MutatorState::ProcedureMutator { params } => params
                .iter()
                .map(|p| sanitize_ident(p, self.target, "arg"))
                .collect(),
            _ => Vec::new(),
        };

        let saved_declared = std::mem::take(&mut self.declared_vars);
        for p in &params {
            self.declared_vars.insert(p.clone());
        }

        let body_start = self.first_statement_input(block, &["STACK", "DO"]);
        let mut lines = Vec::new();

        match self.target {
            CodeTarget::Python => {
                lines.push(format!("def {name}({}):", params.join(", ")));
                let body = self.emit_chain(body_start, 1);
                lines.extend(body);
                if is_return {
                    let ret = self.emit_input_expr(block, &["RETURN", "VALUE"], "None");
                    lines.push(format!("{}return {}", self.indent(1), ret.code));
                } else if lines.len() == 1 {
                    lines.push(format!("{}pass", self.indent(1)));
                }
            }
            CodeTarget::JavaScript => {
                lines.push(format!("function {name}({}) {{", params.join(", ")));
                let body = self.emit_chain(body_start, 1);
                lines.extend(body);
                if is_return {
                    let ret = self.emit_input_expr(block, &["RETURN", "VALUE"], "null");
                    lines.push(format!("{}return {};", self.indent(1), ret.code));
                }
                lines.push("}".to_owned());
            }
            CodeTarget::Rust => {
                let typed_params = params
                    .iter()
                    .map(|p| format!("{p}: f64"))
                    .collect::<Vec<_>>()
                    .join(", ");
                if is_return {
                    lines.push(format!("fn {name}({typed_params}) -> f64 {{"));
                } else {
                    lines.push(format!("fn {name}({typed_params}) {{"));
                }
                let body = self.emit_chain(body_start, 1);
                lines.extend(body);
                if is_return {
                    let ret = self.emit_input_expr(block, &["RETURN", "VALUE"], "0.0");
                    lines.push(format!("{}{}", self.indent(1), ret.code));
                }
                lines.push("}".to_owned());
            }
            CodeTarget::Lua => {
                lines.push(format!("local function {name}({})", params.join(", ")));
                let body = self.emit_chain(body_start, 1);
                lines.extend(body);
                if is_return {
                    let ret = self.emit_input_expr(block, &["RETURN", "VALUE"], "nil");
                    lines.push(format!("{}return {}", self.indent(1), ret.code));
                }
                lines.push("end".to_owned());
            }
        }

        self.declared_vars = saved_declared;
        if block.disabled {
            self.comment_lines(lines)
        } else {
            lines
        }
    }

    fn emit_event_hat(&mut self, id: &str) -> Vec<String> {
        let Some(block) = self.ws.blocks.get(id) else {
            return Vec::new();
        };
        let (fn_name, comment) = if block.kind == "event_every_seconds" {
            let secs = field_number(block, &["SECONDS", "INTERVAL", "SEC"]).unwrap_or(1.0);
            let label = format_num(secs);
            let safe = label.replace('.', "_");
            (format!("on_every_{safe}s"), format!("Every {label}s"))
        } else {
            let pin = field_dropdown(block, &["PIN"]).unwrap_or_else(|| "GPIO17".to_owned());
            let edge = field_dropdown(block, &["EDGE", "STATE", "TRIGGER"])
                .unwrap_or_else(|| "RISING".to_owned());
            (
                format!(
                    "on_{}_{}",
                    pin.to_ascii_lowercase(),
                    edge.to_ascii_lowercase()
                ),
                format!("On {pin} {edge}"),
            )
        };

        let body_start = self
            .first_statement_input(block, &["DO", "STACK"])
            .or(block.next.as_deref());
        let saved_declared = std::mem::take(&mut self.declared_vars);
        let mut lines = Vec::new();
        match self.target {
            CodeTarget::Python => {
                lines.push(format!("{}{comment}", self.comment_prefix));
                lines.push(format!("def {fn_name}():"));
                let body = self.emit_chain(body_start, 1);
                if body.is_empty() {
                    lines.push(format!("{}pass", self.indent(1)));
                } else {
                    lines.extend(body);
                }
            }
            CodeTarget::JavaScript => {
                lines.push(format!("{}{comment}", self.comment_prefix));
                lines.push(format!("function {fn_name}() {{"));
                lines.extend(self.emit_chain(body_start, 1));
                lines.push("}".to_owned());
            }
            CodeTarget::Rust => {
                lines.push(format!("{}{comment}", self.comment_prefix));
                lines.push(format!("fn {fn_name}() {{"));
                lines.extend(self.emit_chain(body_start, 1));
                lines.push("}".to_owned());
            }
            CodeTarget::Lua => {
                lines.push(format!("{}{comment}", self.comment_prefix));
                lines.push(format!("local function {fn_name}()"));
                lines.extend(self.emit_chain(body_start, 1));
                lines.push("end".to_owned());
            }
        }
        self.declared_vars = saved_declared;
        if block.disabled {
            self.comment_lines(lines)
        } else {
            lines
        }
    }

    fn collect_nested_only_vars(&self, roots: &[String]) -> BTreeSet<String> {
        let mut top_level_assigned = BTreeSet::new();
        let mut nested_assigned = BTreeSet::new();
        let mut seen = BTreeSet::new();

        for root_id in roots {
            let mut cur = Some(root_id.as_str());
            while let Some(id) = cur {
                if !seen.insert(id.to_owned()) {
                    break;
                }
                let Some(block) = self.ws.blocks.get(id) else {
                    break;
                };
                if block.kind == "variables_set"
                    && !block.disabled
                    && let Some(v) = field_var(block, &["VAR"])
                {
                    top_level_assigned.insert(sanitize_ident(&v, self.target, "v"));
                }
                for child_id in block.statement_inputs.values() {
                    self.collect_vars_recursive(child_id, &mut nested_assigned, &mut seen);
                }
                cur = block.next.as_deref();
            }
        }

        nested_assigned
            .difference(&top_level_assigned)
            .cloned()
            .collect()
    }

    fn collect_vars_recursive(
        &self,
        start_id: &str,
        out: &mut BTreeSet<String>,
        seen: &mut BTreeSet<String>,
    ) {
        let mut cur = Some(start_id);
        while let Some(id) = cur {
            if !seen.insert(id.to_owned()) {
                break;
            }
            let Some(block) = self.ws.blocks.get(id) else {
                break;
            };
            if block.kind == "variables_set"
                && !block.disabled
                && let Some(v) = field_var(block, &["VAR"])
            {
                out.insert(sanitize_ident(&v, self.target, "v"));
            }
            for child_id in block.statement_inputs.values() {
                self.collect_vars_recursive(child_id, out, seen);
            }
            cur = block.next.as_deref();
        }
    }

    fn emit_chain(&mut self, start_id: Option<&str>, indent: usize) -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = start_id.map(str::to_owned);
        let mut chain_seen = BTreeSet::new();

        while let Some(id) = cur {
            if !chain_seen.insert(id.clone()) || self.depth >= MAX_CODEGEN_DEPTH {
                break;
            }
            let Some(next_id) = self.ws.blocks.get(&id).and_then(|b| b.next.clone()) else {
                out.extend(self.emit_statement(&id, indent));
                break;
            };
            out.extend(self.emit_statement(&id, indent));
            cur = Some(next_id);
        }
        out
    }

    fn emit_statement(&mut self, id: &str, indent: usize) -> Vec<String> {
        if !self.visiting.insert(id.to_owned()) || self.depth >= MAX_CODEGEN_DEPTH {
            return vec![format!(
                "{}{}cycle detected: {id}",
                self.indent(indent),
                self.comment_prefix
            )];
        }
        self.depth += 1;

        let lines = if let Some(block) = self.ws.blocks.get(id) {
            let mut emitted = self.emit_statement_inner(block, indent);
            if block.disabled {
                emitted = self.comment_lines(emitted);
            }
            emitted
        } else {
            Vec::new()
        };

        self.depth -= 1;
        self.visiting.remove(id);
        lines
    }

    fn emit_statement_inner(&mut self, block: &BlockInstance, indent: usize) -> Vec<String> {
        let pad = self.indent(indent);
        match block.kind.as_str() {
            "event_when_start" => Vec::new(),

            "event_broadcast" => {
                let msg = if self.find_input_id(block, &["MESSAGE", "MSG", "EVENT"]).is_some() {
                    self.emit_input_expr(block, &["MESSAGE", "MSG", "EVENT"], "\"\"")
                        .code
                } else {
                    let s = field_text(block, &["MESSAGE", "MSG", "EVENT", "NAME"])
                        .unwrap_or_default();
                    quote_str(&s)
                };
                vec![match self.target {
                    CodeTarget::Python => format!("{pad}events.broadcast({msg})"),
                    CodeTarget::JavaScript => format!("{pad}events.broadcast({msg});"),
                    CodeTarget::Rust => format!("{pad}events::broadcast({msg});"),
                    CodeTarget::Lua => format!("{pad}events.broadcast({msg})"),
                }]
            }

            "controls_if" => self.emit_if(block, indent),
            "controls_repeat_ext" => self.emit_repeat(block, indent),
            "controls_whileUntil" => self.emit_while_until(block, indent),
            "controls_for" => self.emit_for(block, indent),
            "controls_forEach" => self.emit_for_each(block, indent),

            "controls_flow_statements" => {
                let flow = field_dropdown(block, &["FLOW"]).unwrap_or_else(|| "BREAK".to_owned());
                let is_break = flow.eq_ignore_ascii_case("BREAK");
                let stmt = match (self.target, is_break) {
                    (CodeTarget::Python, true) => "break",
                    (CodeTarget::Python, false) => "continue",
                    (CodeTarget::JavaScript, true) => "break;",
                    (CodeTarget::JavaScript, false) => "continue;",
                    (CodeTarget::Rust, true) => "break;",
                    (CodeTarget::Rust, false) => "continue;",
                    (CodeTarget::Lua, true) => "break",
                    (CodeTarget::Lua, false) => "-- continue",
                };
                vec![format!("{pad}{stmt}")]
            }

            "variables_set" => {
                let raw_var = field_var(block, &["VAR"]).unwrap_or_else(|| "item".to_owned());
                let var = sanitize_ident(&raw_var, self.target, "item");
                let val = self.emit_input_expr(block, &["VALUE", "VAL"], self.default_zero());
                let first_decl = self.declared_vars.insert(var.clone());
                vec![match (self.target, first_decl) {
                    (CodeTarget::Python, _) => format!("{pad}{var} = {}", val.code),
                    (CodeTarget::JavaScript, true) => format!("{pad}let {var} = {};", val.code),
                    (CodeTarget::JavaScript, false) => format!("{pad}{var} = {};", val.code),
                    (CodeTarget::Rust, true) => format!("{pad}let mut {var} = {};", val.code),
                    (CodeTarget::Rust, false) => format!("{pad}{var} = {};", val.code),
                    (CodeTarget::Lua, true) => format!("{pad}local {var} = {}", val.code),
                    (CodeTarget::Lua, false) => format!("{pad}{var} = {}", val.code),
                }]
            }

            "math_change" => {
                let raw_var = field_var(block, &["VAR"]).unwrap_or_else(|| "item".to_owned());
                let var = sanitize_ident(&raw_var, self.target, "item");
                let delta = self.emit_input_expr(block, &["DELTA", "VALUE"], "1");
                vec![match self.target {
                    CodeTarget::Python => format!("{pad}{var} += {}", delta.code),
                    CodeTarget::JavaScript | CodeTarget::Rust => {
                        format!("{pad}{var} += {};", delta.code)
                    }
                    CodeTarget::Lua => format!("{pad}{var} = {var} + {}", delta.wrap_left(PREC_ADD)),
                }]
            }

            "text_print" => {
                let val = self.emit_input_expr(block, &["TEXT", "VALUE"], "\"\"");
                vec![match self.target {
                    CodeTarget::Python | CodeTarget::Lua => format!("{pad}print({})", val.code),
                    CodeTarget::JavaScript => format!("{pad}console.log({});", val.code),
                    CodeTarget::Rust => format!("{pad}println!(\"{{:?}}\", {});", val.code),
                }]
            }

            "lists_append" => {
                let list_expr = if let Some(var_name) = field_var(block, &["VAR", "LIST"]) {
                    sanitize_ident(&var_name, self.target, "list")
                } else {
                    self.emit_input_expr(block, &["LIST", "VALUE"], "list").code
                };
                let item = self.emit_input_expr(block, &["ITEM", "VALUE"], self.default_zero());
                vec![match self.target {
                    CodeTarget::Python => format!("{pad}{list_expr}.append({})", item.code),
                    CodeTarget::JavaScript | CodeTarget::Rust => {
                        format!("{pad}{list_expr}.push({});", item.code)
                    }
                    CodeTarget::Lua => format!("{pad}table.insert({list_expr}, {})", item.code),
                }]
            }

            "procedures_callnoreturn" => {
                let call = self.emit_proc_call(block);
                vec![match self.target {
                    CodeTarget::Python | CodeTarget::Lua => format!("{pad}{call}"),
                    CodeTarget::JavaScript | CodeTarget::Rust => format!("{pad}{call};"),
                }]
            }

            "hw_gpio_write" => {
                let pin = field_dropdown(block, &["PIN"]).unwrap_or_else(|| "GPIO27".to_owned());
                let state = if self.find_input_id(block, &["STATE", "VALUE"]).is_some() {
                    self.emit_input_expr(block, &["STATE", "VALUE"], "\"LOW\"")
                        .code
                } else {
                    let s =
                        field_dropdown(block, &["STATE", "VALUE"]).unwrap_or_else(|| "LOW".to_owned());
                    quote_str(&s)
                };
                vec![match self.target {
                    CodeTarget::Python => format!("{pad}gpio.write({}, {state})", quote_str(&pin)),
                    CodeTarget::JavaScript => {
                        format!("{pad}hw.gpioWrite({}, {state});", quote_str(&pin))
                    }
                    CodeTarget::Rust => format!("{pad}hw::gpio_write({}, {state});", quote_str(&pin)),
                    CodeTarget::Lua => format!("{pad}hw.gpio_write({}, {state})", quote_str(&pin)),
                }]
            }

            "hw_set_pwm" => {
                let pin = field_dropdown(block, &["PIN"]).unwrap_or_else(|| "GPIO18".to_owned());
                let duty = if self.find_input_id(block, &["DUTY", "VALUE", "PWM"]).is_some() {
                    self.emit_input_expr(block, &["DUTY", "VALUE", "PWM"], "0")
                        .code
                } else {
                    format_num(field_number(block, &["DUTY", "VALUE", "PWM"]).unwrap_or(0.0))
                };
                vec![match self.target {
                    CodeTarget::Python => format!("{pad}pwm.set({}, {duty})", quote_str(&pin)),
                    CodeTarget::JavaScript => format!("{pad}hw.setPwm({}, {duty});", quote_str(&pin)),
                    CodeTarget::Rust => format!("{pad}hw::set_pwm({}, {duty});", quote_str(&pin)),
                    CodeTarget::Lua => format!("{pad}hw.set_pwm({}, {duty})", quote_str(&pin)),
                }]
            }

            "hw_set_led" => {
                let led =
                    field_dropdown(block, &["LED"]).unwrap_or_else(|| "STATUS_LED".to_owned());
                let on = field_checkbox(block, &["ON", "ENABLED", "STATE"]).unwrap_or(true);
                let on_lit = self.bool_lit(on);
                let colour = if self.find_input_id(block, &["COLOUR", "COLOR"]).is_some() {
                    self.emit_input_expr(block, &["COLOUR", "COLOR"], "\"#1677FF\"")
                        .code
                } else {
                    let c = field_colour(block, &["COLOUR", "COLOR"])
                        .unwrap_or_else(|| "#1677FF".to_owned());
                    quote_str(&c)
                };
                vec![match self.target {
                    CodeTarget::Python => {
                        format!("{pad}led.set({}, {on_lit}, {colour})", quote_str(&led))
                    }
                    CodeTarget::JavaScript => {
                        format!("{pad}hw.setLed({}, {on_lit}, {colour});", quote_str(&led))
                    }
                    CodeTarget::Rust => {
                        format!("{pad}hw::set_led({}, {on_lit}, {colour});", quote_str(&led))
                    }
                    CodeTarget::Lua => {
                        format!("{pad}hw.set_led({}, {on_lit}, {colour})", quote_str(&led))
                    }
                }]
            }

            "hw_sleep_ms" => {
                let ms_expr = if self.find_input_id(block, &["MS", "DURATION", "TIME"]).is_some() {
                    self.emit_input_expr(block, &["MS", "DURATION", "TIME"], "100")
                } else {
                    ExprCode::atom(format_num(
                        field_number(block, &["MS", "DURATION", "TIME"]).unwrap_or(100.0),
                    ))
                };
                vec![match self.target {
                    CodeTarget::Python => {
                        self.needs_time = true;
                        format!("{pad}time.sleep({} / 1000)", ms_expr.wrap_left(PREC_MUL))
                    }
                    CodeTarget::JavaScript => format!("{pad}hw.sleepMs({});", ms_expr.code),
                    CodeTarget::Rust => format!("{pad}hw::sleep_ms({});", ms_expr.code),
                    CodeTarget::Lua => format!("{pad}hw.sleep_ms({})", ms_expr.code),
                }]
            }

            "hw_send_telemetry" => {
                let key = if self.find_input_id(block, &["KEY", "METRIC", "NAME"]).is_some() {
                    self.emit_input_expr(block, &["KEY", "METRIC", "NAME"], "\"metric\"")
                        .code
                } else {
                    let k = field_text(block, &["KEY", "METRIC", "NAME"])
                        .unwrap_or_else(|| "metric".to_owned());
                    quote_str(&k)
                };
                let val = self.emit_input_expr(block, &["VALUE", "VAL"], "0");
                vec![match self.target {
                    CodeTarget::Python => format!("{pad}telemetry.send({key}, {})", val.code),
                    CodeTarget::JavaScript => format!("{pad}hw.sendTelemetry({key}, {});", val.code),
                    CodeTarget::Rust => format!("{pad}hw::send_telemetry({key}, {});", val.code),
                    CodeTarget::Lua => format!("{pad}hw.send_telemetry({key}, {})", val.code),
                }]
            }

            other => {
                let expr = self.emit_expr_inner(block);
                if matches!(block.shape, BlockShapeKind::Value | BlockShapeKind::Boolean) {
                    vec![match self.target {
                        CodeTarget::Python | CodeTarget::Lua => format!("{pad}{}", expr.code),
                        CodeTarget::JavaScript | CodeTarget::Rust => format!("{pad}{};", expr.code),
                    }]
                } else {
                    vec![format!("{pad}{}unsupported block: {other}", self.comment_prefix)]
                }
            }
        }
    }

    fn emit_if(&mut self, block: &BlockInstance, indent: usize) -> Vec<String> {
        let pad = self.indent(indent);
        let (else_if_count, has_else) = if_branch_shape(block);
        let mut lines = Vec::new();

        for i in 0..=else_if_count {
            let cond = self.emit_input_expr(
                block,
                &[&format!("IF{i}")],
                self.bool_lit(false),
            );
            let header = match (self.target, i == 0) {
                (CodeTarget::Python, true) => format!("{pad}if {}:", cond.code),
                (CodeTarget::Python, false) => format!("{pad}elif {}:", cond.code),
                (CodeTarget::JavaScript, true) => format!("{pad}if ({}) {{", cond.code),
                (CodeTarget::JavaScript, false) => format!("{pad}}} else if ({}) {{", cond.code),
                (CodeTarget::Rust, true) => format!("{pad}if {} {{", cond.code),
                (CodeTarget::Rust, false) => format!("{pad}}} else if {} {{", cond.code),
                (CodeTarget::Lua, true) => format!("{pad}if {} then", cond.code),
                (CodeTarget::Lua, false) => format!("{pad}elseif {} then", cond.code),
            };
            lines.push(header);
            let body_start = block.statement_inputs.get(&format!("DO{i}")).map(String::as_str);
            let body = self.emit_chain(body_start, indent + 1);
            if body.is_empty() && self.target == CodeTarget::Python {
                lines.push(format!("{}pass", self.indent(indent + 1)));
            } else {
                lines.extend(body);
            }
        }

        if has_else {
            lines.push(match self.target {
                CodeTarget::Python => format!("{pad}else:"),
                CodeTarget::JavaScript | CodeTarget::Rust => format!("{pad}}} else {{"),
                CodeTarget::Lua => format!("{pad}else"),
            });
            let body_start = block.statement_inputs.get("ELSE").map(String::as_str);
            let body = self.emit_chain(body_start, indent + 1);
            if body.is_empty() && self.target == CodeTarget::Python {
                lines.push(format!("{}pass", self.indent(indent + 1)));
            } else {
                lines.extend(body);
            }
        }

        match self.target {
            CodeTarget::Python => {}
            CodeTarget::JavaScript | CodeTarget::Rust => lines.push(format!("{pad}}}")),
            CodeTarget::Lua => lines.push(format!("{pad}end")),
        }

        lines
    }

    fn emit_repeat(&mut self, block: &BlockInstance, indent: usize) -> Vec<String> {
        let pad = self.indent(indent);
        let times = if self.find_input_id(block, &["TIMES", "NUM"]).is_some() {
            self.emit_input_expr(block, &["TIMES", "NUM"], "1")
        } else {
            ExprCode::atom(format_num(field_number(block, &["TIMES", "NUM"]).unwrap_or(1.0)))
        };
        let mut lines = Vec::new();
        lines.push(match self.target {
            CodeTarget::Python => format!("{pad}for _ in range(int({})):", times.code),
            CodeTarget::JavaScript => {
                format!("{pad}for (let _i = 0; _i < {}; _i++) {{", times.code)
            }
            CodeTarget::Rust => {
                format!("{pad}for _ in 0..({} as usize) {{", times.wrap_left(PREC_ATOM))
            }
            CodeTarget::Lua => format!("{pad}for _ = 1, {} do", times.code),
        });
        let body = self.emit_chain(self.first_statement_input(block, &["DO", "STACK"]), indent + 1);
        if body.is_empty() && self.target == CodeTarget::Python {
            lines.push(format!("{}pass", self.indent(indent + 1)));
        } else {
            lines.extend(body);
        }
        match self.target {
            CodeTarget::Python => {}
            CodeTarget::JavaScript | CodeTarget::Rust => lines.push(format!("{pad}}}")),
            CodeTarget::Lua => lines.push(format!("{pad}end")),
        }
        lines
    }

    fn emit_while_until(&mut self, block: &BlockInstance, indent: usize) -> Vec<String> {
        let pad = self.indent(indent);
        let mode = field_dropdown(block, &["MODE"]).unwrap_or_else(|| "WHILE".to_owned());
        let is_until = mode.eq_ignore_ascii_case("UNTIL");
        let cond = self.emit_input_expr(block, &["BOOL", "COND"], self.bool_lit(false));
        let final_cond = if is_until {
            match self.target {
                CodeTarget::Python | CodeTarget::Lua => {
                    format!("not {}", cond.wrap_left(PREC_UNARY))
                }
                CodeTarget::JavaScript | CodeTarget::Rust => {
                    format!("!{}", cond.wrap_left(PREC_UNARY))
                }
            }
        } else {
            cond.code
        };
        let mut lines = Vec::new();
        lines.push(match self.target {
            CodeTarget::Python => format!("{pad}while {final_cond}:"),
            CodeTarget::JavaScript | CodeTarget::Rust => format!("{pad}while ({final_cond}) {{"),
            CodeTarget::Lua => format!("{pad}while {final_cond} do"),
        });
        let body = self.emit_chain(self.first_statement_input(block, &["DO", "STACK"]), indent + 1);
        if body.is_empty() && self.target == CodeTarget::Python {
            lines.push(format!("{}pass", self.indent(indent + 1)));
        } else {
            lines.extend(body);
        }
        match self.target {
            CodeTarget::Python => {}
            CodeTarget::JavaScript | CodeTarget::Rust => lines.push(format!("{pad}}}")),
            CodeTarget::Lua => lines.push(format!("{pad}end")),
        }
        lines
    }

    fn emit_for(&mut self, block: &BlockInstance, indent: usize) -> Vec<String> {
        let pad = self.indent(indent);
        let raw_var = field_var(block, &["VAR"]).unwrap_or_else(|| "i".to_owned());
        let var = sanitize_ident(&raw_var, self.target, "i");
        let from = self.emit_input_expr(block, &["FROM"], "0");
        let to = self.emit_input_expr(block, &["TO"], "10");
        let step = self.emit_input_expr(block, &["BY", "STEP"], "1");

        let saved_had = self.declared_vars.contains(&var);
        self.declared_vars.insert(var.clone());

        let mut lines = Vec::new();
        match self.target {
            CodeTarget::Python => {
                lines.push(format!(
                    "{pad}for {var} in range(int({}), int({}) + 1, int({})):",
                    from.code, to.code, step.code
                ));
            }
            CodeTarget::JavaScript => {
                lines.push(format!(
                    "{pad}for (let {var} = {}; {var} <= {}; {var} += {}) {{",
                    from.code, to.code, step.code
                ));
            }
            CodeTarget::Rust => {
                lines.push(format!("{pad}let mut {var} = {};", from.code));
                lines.push(format!("{pad}while {var} <= {} {{", to.code));
            }
            CodeTarget::Lua => {
                lines.push(format!(
                    "{pad}for {var} = {}, {}, {} do",
                    from.code, to.code, step.code
                ));
            }
        }
        let body = self.emit_chain(self.first_statement_input(block, &["DO", "STACK"]), indent + 1);
        if body.is_empty() && self.target == CodeTarget::Python {
            lines.push(format!("{}pass", self.indent(indent + 1)));
        } else {
            lines.extend(body);
        }
        if self.target == CodeTarget::Rust {
            lines.push(format!("{}{var} += {};", self.indent(indent + 1), step.code));
        }
        match self.target {
            CodeTarget::Python => {}
            CodeTarget::JavaScript | CodeTarget::Rust => lines.push(format!("{pad}}}")),
            CodeTarget::Lua => lines.push(format!("{pad}end")),
        }

        if !saved_had {
            self.declared_vars.remove(&var);
        }
        lines
    }

    fn emit_for_each(&mut self, block: &BlockInstance, indent: usize) -> Vec<String> {
        let pad = self.indent(indent);
        let raw_var = field_var(block, &["VAR"]).unwrap_or_else(|| "item".to_owned());
        let var = sanitize_ident(&raw_var, self.target, "item");
        let list = self.emit_input_expr(block, &["LIST", "VALUE"], "items");

        let saved_had = self.declared_vars.contains(&var);
        self.declared_vars.insert(var.clone());

        let mut lines = Vec::new();
        lines.push(match self.target {
            CodeTarget::Python => format!("{pad}for {var} in {}:", list.code),
            CodeTarget::JavaScript => format!("{pad}for (const {var} of {}) {{", list.code),
            CodeTarget::Rust => format!("{pad}for {var} in &{} {{", list.wrap_left(PREC_UNARY)),
            CodeTarget::Lua => format!("{pad}for _, {var} in ipairs({}) do", list.code),
        });
        let body = self.emit_chain(self.first_statement_input(block, &["DO", "STACK"]), indent + 1);
        if body.is_empty() && self.target == CodeTarget::Python {
            lines.push(format!("{}pass", self.indent(indent + 1)));
        } else {
            lines.extend(body);
        }
        match self.target {
            CodeTarget::Python => {}
            CodeTarget::JavaScript | CodeTarget::Rust => lines.push(format!("{pad}}}")),
            CodeTarget::Lua => lines.push(format!("{pad}end")),
        }

        if !saved_had {
            self.declared_vars.remove(&var);
        }
        lines
    }

    fn emit_input_expr(&mut self, parent: &BlockInstance, names: &[&str], default: &str) -> ExprCode {
        if let Some(child_id) = self.find_input_id(parent, names) {
            self.emit_expr(&child_id)
        } else {
            ExprCode::atom(default)
        }
    }

    fn emit_expr(&mut self, id: &str) -> ExprCode {
        if !self.visiting.insert(id.to_owned()) || self.depth >= MAX_CODEGEN_DEPTH {
            return ExprCode::atom(self.default_zero());
        }
        self.depth += 1;
        let out = if let Some(block) = self.ws.blocks.get(id) {
            self.emit_expr_inner(block)
        } else {
            ExprCode::atom(self.default_zero())
        };
        self.depth -= 1;
        self.visiting.remove(id);
        out
    }

    fn emit_expr_inner(&mut self, block: &BlockInstance) -> ExprCode {
        match block.kind.as_str() {
            "math_number" => {
                let n = field_number(block, &["NUM", "VALUE"]).unwrap_or(0.0);
                ExprCode::atom(format_num(n))
            }

            "math_arithmetic" => {
                let op = field_dropdown(block, &["OP"]).unwrap_or_else(|| "ADD".to_owned());
                let a = self.emit_input_expr(block, &["A"], "0");
                let b = self.emit_input_expr(block, &["B"], "0");
                match op.to_ascii_uppercase().as_str() {
                    "ADD" => ExprCode::new(
                        format!("{} + {}", a.wrap_left(PREC_ADD), b.wrap_left(PREC_ADD)),
                        PREC_ADD,
                    ),
                    "MINUS" => ExprCode::new(
                        format!("{} - {}", a.wrap_left(PREC_ADD), b.wrap_eq(PREC_ADD)),
                        PREC_ADD,
                    ),
                    "MULTIPLY" => ExprCode::new(
                        format!("{} * {}", a.wrap_left(PREC_MUL), b.wrap_left(PREC_MUL)),
                        PREC_MUL,
                    ),
                    "DIVIDE" => ExprCode::new(
                        format!("{} / {}", a.wrap_left(PREC_MUL), b.wrap_eq(PREC_MUL)),
                        PREC_MUL,
                    ),
                    "POWER" => match self.target {
                        CodeTarget::Python | CodeTarget::JavaScript => ExprCode::new(
                            format!(
                                "{} ** {}",
                                a.wrap_eq(PREC_POWER),
                                b.wrap_left(PREC_POWER)
                            ),
                            PREC_POWER,
                        ),
                        CodeTarget::Lua => ExprCode::new(
                            format!("{} ^ {}", a.wrap_eq(PREC_POWER), b.wrap_left(PREC_POWER)),
                            PREC_POWER,
                        ),
                        CodeTarget::Rust => ExprCode::atom(format!(
                            "({} as f64).powf({} as f64)",
                            a.code, b.code
                        )),
                    },
                    _ => ExprCode::new(
                        format!("{} + {}", a.wrap_left(PREC_ADD), b.wrap_left(PREC_ADD)),
                        PREC_ADD,
                    ),
                }
            }

            "math_single" => {
                let op = field_dropdown(block, &["OP"]).unwrap_or_else(|| "ABS".to_owned());
                let n = self.emit_input_expr(block, &["NUM", "A"], "0");
                match op.to_ascii_uppercase().as_str() {
                    "NEG" => ExprCode::new(format!("-{}", n.wrap_eq(PREC_UNARY)), PREC_UNARY),
                    "ROOT" => match self.target {
                        CodeTarget::Python => {
                            self.needs_math = true;
                            ExprCode::atom(format!("math.sqrt({})", n.code))
                        }
                        CodeTarget::JavaScript => ExprCode::atom(format!("Math.sqrt({})", n.code)),
                        CodeTarget::Rust => {
                            ExprCode::atom(format!("{}.sqrt()", n.wrap_tight(PREC_ATOM)))
                        }
                        CodeTarget::Lua => ExprCode::atom(format!("math.sqrt({})", n.code)),
                    },
                    "ABS" => match self.target {
                        CodeTarget::Python => ExprCode::atom(format!("abs({})", n.code)),
                        CodeTarget::JavaScript => ExprCode::atom(format!("Math.abs({})", n.code)),
                        CodeTarget::Rust => {
                            ExprCode::atom(format!("{}.abs()", n.wrap_tight(PREC_ATOM)))
                        }
                        CodeTarget::Lua => ExprCode::atom(format!("math.abs({})", n.code)),
                    },
                    "ROUND" => match self.target {
                        CodeTarget::Python => ExprCode::atom(format!("round({})", n.code)),
                        CodeTarget::JavaScript => ExprCode::atom(format!("Math.round({})", n.code)),
                        CodeTarget::Rust => {
                            ExprCode::atom(format!("{}.round()", n.wrap_tight(PREC_ATOM)))
                        }
                        CodeTarget::Lua => {
                            ExprCode::atom(format!("math.floor({} + 0.5)", n.wrap_left(PREC_ADD)))
                        }
                    },
                    "SIN" => match self.target {
                        CodeTarget::Python => {
                            self.needs_math = true;
                            ExprCode::atom(format!("math.sin({})", n.code))
                        }
                        CodeTarget::JavaScript => ExprCode::atom(format!("Math.sin({})", n.code)),
                        CodeTarget::Rust => {
                            ExprCode::atom(format!("{}.sin()", n.wrap_tight(PREC_ATOM)))
                        }
                        CodeTarget::Lua => ExprCode::atom(format!("math.sin({})", n.code)),
                    },
                    "COS" => match self.target {
                        CodeTarget::Python => {
                            self.needs_math = true;
                            ExprCode::atom(format!("math.cos({})", n.code))
                        }
                        CodeTarget::JavaScript => ExprCode::atom(format!("Math.cos({})", n.code)),
                        CodeTarget::Rust => {
                            ExprCode::atom(format!("{}.cos()", n.wrap_tight(PREC_ATOM)))
                        }
                        CodeTarget::Lua => ExprCode::atom(format!("math.cos({})", n.code)),
                    },
                    _ => n,
                }
            }

            "math_modulo" => {
                let a = self.emit_input_expr(block, &["DIVIDEND", "A"], "0");
                let b = self.emit_input_expr(block, &["DIVISOR", "B"], "1");
                ExprCode::new(
                    format!("{} % {}", a.wrap_left(PREC_MUL), b.wrap_eq(PREC_MUL)),
                    PREC_MUL,
                )
            }

            "math_constrain" => {
                let val = self.emit_input_expr(block, &["VALUE", "VAL", "NUM"], "0");
                let low = self.emit_input_expr(block, &["LOW", "MIN"], "0");
                let high = self.emit_input_expr(block, &["HIGH", "MAX"], "100");
                match self.target {
                    CodeTarget::Python => ExprCode::atom(format!(
                        "max({}, min({}, {}))",
                        low.code, high.code, val.code
                    )),
                    CodeTarget::JavaScript => ExprCode::atom(format!(
                        "Math.min(Math.max({}, {}), {})",
                        val.code, low.code, high.code
                    )),
                    CodeTarget::Rust => ExprCode::atom(format!(
                        "({}).clamp({}, {})",
                        val.code, low.code, high.code
                    )),
                    CodeTarget::Lua => ExprCode::atom(format!(
                        "math.max({}, math.min({}, {}))",
                        low.code, high.code, val.code
                    )),
                }
            }

            "math_random_int" => {
                let from = self.emit_input_expr(block, &["FROM", "MIN"], "1");
                let to = self.emit_input_expr(block, &["TO", "MAX"], "100");
                match self.target {
                    CodeTarget::Python => {
                        self.needs_random = true;
                        ExprCode::atom(format!("random.randint({}, {})", from.code, to.code))
                    }
                    CodeTarget::JavaScript => ExprCode::atom(format!(
                        "Math.floor(Math.random() * ({} - {} + 1)) + {}",
                        to.wrap_left(PREC_ADD),
                        from.wrap_eq(PREC_ADD),
                        from.wrap_left(PREC_ADD)
                    )),
                    CodeTarget::Rust => {
                        ExprCode::atom(format!("rng_range({}, {})", from.code, to.code))
                    }
                    CodeTarget::Lua => {
                        ExprCode::atom(format!("math.random({}, {})", from.code, to.code))
                    }
                }
            }

            "colour_picker" => {
                let hex = field_colour(block, &["COLOUR", "COLOR"])
                    .unwrap_or_else(|| "#1677FF".to_owned());
                ExprCode::atom(quote_str(&hex))
            }

            "logic_boolean" => {
                let b = field_bool(block, &["BOOL"]).unwrap_or(false);
                ExprCode::atom(self.bool_lit(b))
            }

            "logic_compare" => {
                let op = field_dropdown(block, &["OP"]).unwrap_or_else(|| "EQ".to_owned());
                let a = self.emit_input_expr(block, &["A"], "0");
                let b = self.emit_input_expr(block, &["B"], "0");
                let sym = match (self.target, op.to_ascii_uppercase().as_str()) {
                    (CodeTarget::JavaScript, "EQ") => "===",
                    (CodeTarget::JavaScript, "NEQ") => "!==",
                    (CodeTarget::Lua, "NEQ") => "~=",
                    (_, "EQ") => "==",
                    (_, "NEQ") => "!=",
                    (_, "LT") => "<",
                    (_, "LTE") => "<=",
                    (_, "GT") => ">",
                    (_, "GTE") => ">=",
                    _ => "==",
                };
                ExprCode::new(
                    format!("{} {sym} {}", a.wrap_eq(PREC_COMPARE), b.wrap_eq(PREC_COMPARE)),
                    PREC_COMPARE,
                )
            }

            "logic_operation" => {
                let op = field_dropdown(block, &["OP"]).unwrap_or_else(|| "AND".to_owned());
                let is_and = !op.eq_ignore_ascii_case("OR");
                let a = self.emit_input_expr(block, &["A"], self.bool_lit(false));
                let b = self.emit_input_expr(block, &["B"], self.bool_lit(false));
                let (sym, prec) = match (self.target, is_and) {
                    (CodeTarget::Python | CodeTarget::Lua, true) => ("and", PREC_AND),
                    (CodeTarget::Python | CodeTarget::Lua, false) => ("or", PREC_OR),
                    (CodeTarget::JavaScript | CodeTarget::Rust, true) => ("&&", PREC_AND),
                    (CodeTarget::JavaScript | CodeTarget::Rust, false) => ("||", PREC_OR),
                };
                ExprCode::new(
                    format!("{} {sym} {}", a.wrap_left(prec), b.wrap_left(prec)),
                    prec,
                )
            }

            "logic_negate" => {
                let b = self.emit_input_expr(block, &["BOOL", "A"], self.bool_lit(false));
                match self.target {
                    CodeTarget::Python | CodeTarget::Lua => {
                        ExprCode::new(format!("not {}", b.wrap_left(PREC_UNARY)), PREC_UNARY)
                    }
                    CodeTarget::JavaScript | CodeTarget::Rust => {
                        ExprCode::new(format!("!{}", b.wrap_left(PREC_UNARY)), PREC_UNARY)
                    }
                }
            }

            "logic_ternary" => {
                let cond = self.emit_input_expr(block, &["IF"], self.bool_lit(false));
                let then_e = self.emit_input_expr(block, &["THEN"], self.default_zero());
                let else_e = self.emit_input_expr(block, &["ELSE"], self.default_zero());
                match self.target {
                    CodeTarget::Python => ExprCode::new(
                        format!(
                            "{} if {} else {}",
                            then_e.wrap_eq(PREC_TERNARY),
                            cond.wrap_eq(PREC_TERNARY),
                            else_e.wrap_eq(PREC_TERNARY)
                        ),
                        PREC_TERNARY,
                    ),
                    CodeTarget::JavaScript => ExprCode::new(
                        format!(
                            "{} ? {} : {}",
                            cond.wrap_eq(PREC_TERNARY),
                            then_e.wrap_eq(PREC_TERNARY),
                            else_e.wrap_eq(PREC_TERNARY)
                        ),
                        PREC_TERNARY,
                    ),
                    CodeTarget::Rust => ExprCode::new(
                        format!("if {} {{ {} }} else {{ {} }}", cond.code, then_e.code, else_e.code),
                        PREC_TERNARY,
                    ),
                    CodeTarget::Lua => ExprCode::new(
                        format!(
                            "(function() if {} then return {} else return {} end end)()",
                            cond.code, then_e.code, else_e.code
                        ),
                        PREC_ATOM,
                    ),
                }
            }

            "text_literal" => {
                let s = field_text(block, &["TEXT", "VALUE"]).unwrap_or_default();
                ExprCode::atom(quote_str(&s))
            }

            "text_join" => {
                let items = self.emit_indexed_items(block, "ADD", self.default_empty_str());
                if items.is_empty() {
                    return ExprCode::atom("\"\"");
                }
                match self.target {
                    CodeTarget::Python => {
                        let mapped: Vec<String> =
                            items.iter().map(|e| format!("str({})", e.code)).collect();
                        ExprCode::atom(format!("\"\".join([{}])", mapped.join(", ")))
                    }
                    CodeTarget::JavaScript => {
                        let joined = items
                            .iter()
                            .map(|e| e.code.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        ExprCode::atom(format!("[{joined}].join(\"\")"))
                    }
                    CodeTarget::Rust => {
                        let fmt_holes = "{}".repeat(items.len());
                        let args = items
                            .iter()
                            .map(|e| e.code.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        ExprCode::atom(format!("format!(\"{fmt_holes}\", {args})"))
                    }
                    CodeTarget::Lua => {
                        if items.len() == 1 {
                            ExprCode::atom(format!("tostring({})", items[0].code))
                        } else {
                            let parts = items
                                .iter()
                                .map(|e| format!("tostring({})", e.code))
                                .collect::<Vec<_>>()
                                .join(" .. ");
                            ExprCode::new(parts, PREC_CONCAT)
                        }
                    }
                }
            }

            "text_length" => {
                let val = self.emit_input_expr(block, &["VALUE", "TEXT"], "\"\"");
                match self.target {
                    CodeTarget::Python => ExprCode::atom(format!("len({})", val.code)),
                    CodeTarget::JavaScript => {
                        ExprCode::atom(format!("{}.length", val.wrap_tight(PREC_ATOM)))
                    }
                    CodeTarget::Rust => {
                        ExprCode::atom(format!("{}.chars().count()", val.wrap_tight(PREC_ATOM)))
                    }
                    CodeTarget::Lua => {
                        ExprCode::new(format!("#{}", val.wrap_left(PREC_UNARY)), PREC_UNARY)
                    }
                }
            }

            "text_changeCase" => {
                let case = field_dropdown(block, &["CASE"]).unwrap_or_else(|| "UPPERCASE".to_owned());
                let val = self.emit_input_expr(block, &["TEXT", "VALUE"], "\"\"");
                match (self.target, case.to_ascii_uppercase().as_str()) {
                    (CodeTarget::Python, "UPPERCASE") => {
                        ExprCode::atom(format!("{}.upper()", val.wrap_tight(PREC_ATOM)))
                    }
                    (CodeTarget::Python, "LOWERCASE") => {
                        ExprCode::atom(format!("{}.lower()", val.wrap_tight(PREC_ATOM)))
                    }
                    (CodeTarget::Python, _) => {
                        ExprCode::atom(format!("{}.title()", val.wrap_tight(PREC_ATOM)))
                    }
                    (CodeTarget::JavaScript, "UPPERCASE") => {
                        ExprCode::atom(format!("{}.toUpperCase()", val.wrap_tight(PREC_ATOM)))
                    }
                    (CodeTarget::JavaScript, "LOWERCASE") => {
                        ExprCode::atom(format!("{}.toLowerCase()", val.wrap_tight(PREC_ATOM)))
                    }
                    (CodeTarget::JavaScript, _) => ExprCode::atom(format!(
                        "{}.replace(/\\b\\w/g, (c) => c.toUpperCase())",
                        val.wrap_tight(PREC_ATOM)
                    )),
                    (CodeTarget::Rust, "UPPERCASE") => {
                        ExprCode::atom(format!("{}.to_uppercase()", val.wrap_tight(PREC_ATOM)))
                    }
                    (CodeTarget::Rust, "LOWERCASE") => {
                        ExprCode::atom(format!("{}.to_lowercase()", val.wrap_tight(PREC_ATOM)))
                    }
                    (CodeTarget::Rust, _) => {
                        ExprCode::atom(format!("title_case(&{})", val.code))
                    }
                    (CodeTarget::Lua, "UPPERCASE") => {
                        ExprCode::atom(format!("string.upper({})", val.code))
                    }
                    (CodeTarget::Lua, "LOWERCASE") => {
                        ExprCode::atom(format!("string.lower({})", val.code))
                    }
                    (CodeTarget::Lua, _) => {
                        ExprCode::atom(format!("title_case({})", val.code))
                    }
                }
            }

            "lists_create_with" => {
                let items = self.emit_indexed_items(block, "ADD", self.default_zero());
                let joined = items
                    .iter()
                    .map(|e| e.code.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                ExprCode::atom(match self.target {
                    CodeTarget::Python | CodeTarget::JavaScript => format!("[{joined}]"),
                    CodeTarget::Rust => format!("vec![{joined}]"),
                    CodeTarget::Lua => format!("{{{joined}}}"),
                })
            }

            "lists_length" => {
                let val = self.emit_input_expr(block, &["VALUE", "LIST"], "[]");
                match self.target {
                    CodeTarget::Python => ExprCode::atom(format!("len({})", val.code)),
                    CodeTarget::JavaScript => {
                        ExprCode::atom(format!("{}.length", val.wrap_tight(PREC_ATOM)))
                    }
                    CodeTarget::Rust => {
                        ExprCode::atom(format!("{}.len()", val.wrap_tight(PREC_ATOM)))
                    }
                    CodeTarget::Lua => {
                        ExprCode::new(format!("#{}", val.wrap_left(PREC_UNARY)), PREC_UNARY)
                    }
                }
            }

            "lists_getIndex" => {
                let list = self.emit_input_expr(block, &["VALUE", "LIST"], "list");
                let at = self.emit_input_expr(block, &["AT", "INDEX"], "0");
                ExprCode::atom(match self.target {
                    CodeTarget::Python => {
                        format!("{}[int({})]", list.wrap_tight(PREC_ATOM), at.code)
                    }
                    CodeTarget::JavaScript => {
                        format!("{}[Math.trunc({})]", list.wrap_tight(PREC_ATOM), at.code)
                    }
                    CodeTarget::Rust => {
                        format!("{}[({}) as usize]", list.wrap_tight(PREC_ATOM), at.code)
                    }
                    CodeTarget::Lua => {
                        format!(
                            "{}[{} + 1]",
                            list.wrap_tight(PREC_ATOM),
                            at.wrap_left(PREC_ADD)
                        )
                    }
                })
            }

            "variables_get" => {
                let raw_var = field_var(block, &["VAR"]).unwrap_or_else(|| "item".to_owned());
                ExprCode::atom(sanitize_ident(&raw_var, self.target, "item"))
            }

            "procedures_callreturn" => ExprCode::atom(self.emit_proc_call(block)),

            "hw_gpio_read" => {
                let pin = field_dropdown(block, &["PIN"]).unwrap_or_else(|| "GPIO17".to_owned());
                ExprCode::atom(match self.target {
                    CodeTarget::Python => format!("gpio.read({})", quote_str(&pin)),
                    CodeTarget::JavaScript => format!("hw.gpioRead({})", quote_str(&pin)),
                    CodeTarget::Rust => format!("hw::gpio_read({})", quote_str(&pin)),
                    CodeTarget::Lua => format!("hw.gpio_read({})", quote_str(&pin)),
                })
            }

            "hw_read_sensor" => {
                let sensor =
                    field_dropdown(block, &["SENSOR"]).unwrap_or_else(|| "TEMP_C".to_owned());
                ExprCode::atom(match self.target {
                    CodeTarget::Python => format!("sensors.read({})", quote_str(&sensor)),
                    CodeTarget::JavaScript => format!("hw.readSensor({})", quote_str(&sensor)),
                    CodeTarget::Rust => format!("hw::read_sensor({})", quote_str(&sensor)),
                    CodeTarget::Lua => format!("hw.read_sensor({})", quote_str(&sensor)),
                })
            }

            _ => ExprCode::atom(self.default_zero()),
        }
    }

    fn emit_proc_call(&mut self, block: &BlockInstance) -> String {
        let raw_name =
            field_text(block, &["NAME", "PROC_NAME"]).unwrap_or_else(|| "fn_custom".to_owned());
        let name = sanitize_ident(&raw_name, self.target, "fn_custom");
        let count = match &block.mutator {
            MutatorState::ProcedureMutator { params } if !params.is_empty() => params.len(),
            _ => max_indexed_input_count(block, "ARG"),
        };
        let mut args = Vec::with_capacity(count);
        for i in 0..count {
            let input_name = format!("ARG{i}");
            let expr = self.emit_input_expr(block, &[&input_name], self.default_zero());
            args.push(expr.code);
        }
        format!("{name}({})", args.join(", "))
    }

    fn emit_indexed_items(
        &mut self,
        block: &BlockInstance,
        prefix: &str,
        default: &str,
    ) -> Vec<ExprCode> {
        let count = match &block.mutator {
            MutatorState::ListCreateMutator { item_count } if prefix == "ADD" => *item_count,
            MutatorState::TextJoinMutator { item_count } if prefix == "ADD" => *item_count,
            _ => max_indexed_input_count(block, prefix),
        };
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let input_name = format!("{prefix}{i}");
            out.push(self.emit_input_expr(block, &[&input_name], default));
        }
        out
    }

    fn find_input_id(&self, block: &BlockInstance, names: &[&str]) -> Option<String> {
        for name in names {
            if let Some(id) = block.value_inputs.get(*name) {
                return Some(id.clone());
            }
        }
        for name in names {
            if let Some(id) = block.shadow_inputs.get(*name) {
                return Some(id.clone());
            }
        }
        None
    }

    fn first_statement_input<'b>(&self, block: &'b BlockInstance, names: &[&str]) -> Option<&'b str> {
        for name in names {
            if let Some(id) = block.statement_inputs.get(*name) {
                return Some(id.as_str());
            }
        }
        block.statement_inputs.values().next().map(String::as_str)
    }

    fn bool_lit(&self, val: bool) -> &'static str {
        match (self.target, val) {
            (CodeTarget::Python, true) => "True",
            (CodeTarget::Python, false) => "False",
            (_, true) => "true",
            (_, false) => "false",
        }
    }

    fn default_zero(&self) -> &'static str {
        "0"
    }

    fn default_empty_str(&self) -> &'static str {
        "\"\""
    }
}

fn if_branch_shape(block: &BlockInstance) -> (usize, bool) {
    match &block.mutator {
        MutatorState::IfMutator {
            else_if_count,
            has_else,
        } => (*else_if_count, *has_else),
        _ => {
            let mut max_idx = 0usize;
            for key in block.value_inputs.keys() {
                if let Some(rest) = key.strip_prefix("IF")
                    && let Ok(idx) = rest.parse::<usize>()
                {
                    max_idx = max_idx.max(idx);
                }
            }
            for key in block.statement_inputs.keys() {
                if let Some(rest) = key.strip_prefix("DO")
                    && let Ok(idx) = rest.parse::<usize>()
                {
                    max_idx = max_idx.max(idx);
                }
            }
            (max_idx, block.statement_inputs.contains_key("ELSE"))
        }
    }
}

fn max_indexed_input_count(block: &BlockInstance, prefix: &str) -> usize {
    let mut max_plus_one = 0usize;
    for key in block.value_inputs.keys().chain(block.shadow_inputs.keys()) {
        if let Some(rest) = key.strip_prefix(prefix)
            && let Ok(idx) = rest.parse::<usize>()
        {
            max_plus_one = max_plus_one.max(idx + 1);
        }
    }
    max_plus_one
}

fn field_number(block: &BlockInstance, names: &[&str]) -> Option<f64> {
    for want in names {
        for f in &block.fields {
            if let BlockField::NumberInput { name, value, .. } = f
                && name == want
            {
                return Some(*value);
            }
        }
    }
    block.fields.iter().find_map(|f| match f {
        BlockField::NumberInput { value, .. } => Some(*value),
        _ => None,
    })
}

fn field_text(block: &BlockInstance, names: &[&str]) -> Option<String> {
    for want in names {
        for f in &block.fields {
            match f {
                BlockField::TextInput { name, value } if name == want => return Some(value.clone()),
                BlockField::Dropdown { name, value, .. } if name == want => {
                    return Some(value.clone());
                }
                _ => {}
            }
        }
    }
    block.fields.iter().find_map(|f| match f {
        BlockField::TextInput { value, .. } => Some(value.clone()),
        BlockField::Dropdown { value, .. } => Some(value.clone()),
        _ => None,
    })
}

fn field_dropdown(block: &BlockInstance, names: &[&str]) -> Option<String> {
    for want in names {
        for f in &block.fields {
            match f {
                BlockField::Dropdown { name, value, .. } if name == want => {
                    return Some(value.clone());
                }
                BlockField::TextInput { name, value } if name == want => return Some(value.clone()),
                _ => {}
            }
        }
    }
    block.fields.iter().find_map(|f| match f {
        BlockField::Dropdown { value, .. } => Some(value.clone()),
        _ => None,
    })
}

fn field_checkbox(block: &BlockInstance, names: &[&str]) -> Option<bool> {
    for want in names {
        for f in &block.fields {
            match f {
                BlockField::Checkbox { name, checked } if name == want => return Some(*checked),
                BlockField::Dropdown { name, value, .. } if name == want => {
                    return Some(parse_bool_str(value));
                }
                _ => {}
            }
        }
    }
    block.fields.iter().find_map(|f| match f {
        BlockField::Checkbox { checked, .. } => Some(*checked),
        _ => None,
    })
}

fn field_bool(block: &BlockInstance, names: &[&str]) -> Option<bool> {
    for want in names {
        for f in &block.fields {
            match f {
                BlockField::Dropdown { name, value, .. } if name == want => {
                    return Some(parse_bool_str(value));
                }
                BlockField::Checkbox { name, checked } if name == want => return Some(*checked),
                _ => {}
            }
        }
    }
    block.fields.iter().find_map(|f| match f {
        BlockField::Checkbox { checked, .. } => Some(*checked),
        BlockField::Dropdown { value, .. } => Some(parse_bool_str(value)),
        _ => None,
    })
}

fn field_colour(block: &BlockInstance, names: &[&str]) -> Option<String> {
    for want in names {
        for f in &block.fields {
            match f {
                BlockField::Colour { name, hex } if name == want => return Some(hex.clone()),
                BlockField::TextInput { name, value } if name == want => return Some(value.clone()),
                _ => {}
            }
        }
    }
    block.fields.iter().find_map(|f| match f {
        BlockField::Colour { hex, .. } => Some(hex.clone()),
        _ => None,
    })
}

fn field_var(block: &BlockInstance, names: &[&str]) -> Option<String> {
    for want in names {
        for f in &block.fields {
            match f {
                BlockField::Variable { name, var_name } if name == want => {
                    return Some(var_name.clone());
                }
                BlockField::TextInput { name, value } if name == want => return Some(value.clone()),
                _ => {}
            }
        }
    }
    block.fields.iter().find_map(|f| match f {
        BlockField::Variable { var_name, .. } => Some(var_name.clone()),
        _ => None,
    })
}

fn parse_bool_str(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_uppercase().as_str(),
        "TRUE" | "HIGH" | "1" | "ON" | "YES"
    )
}

fn format_num(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_owned();
    }
    if (v - v.round()).abs() < 1e-9 && v.abs() < 1e12 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v}")
    }
}

fn quote_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn sanitize_ident(raw: &str, target: CodeTarget, fallback: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else if (ch.is_whitespace() || ch == '-') && !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let out = out.trim_matches('_').to_owned();
    let mut ident = if out.is_empty() {
        fallback.to_owned()
    } else if out.as_bytes()[0].is_ascii_digit() {
        format!("_{out}")
    } else {
        out
    };

    if is_reserved_keyword(&ident, target) {
        ident.push('_');
    }
    ident
}

fn is_reserved_keyword(ident: &str, target: CodeTarget) -> bool {
    let words: &[&str] = match target {
        CodeTarget::Python => &[
            "and", "as", "assert", "break", "class", "continue", "def", "del", "elif", "else",
            "except", "False", "finally", "for", "from", "global", "if", "import", "in", "is",
            "lambda", "None", "nonlocal", "not", "or", "pass", "raise", "return", "True", "try",
            "while", "with", "yield",
        ],
        CodeTarget::JavaScript => &[
            "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete",
            "do", "else", "export", "extends", "false", "finally", "for", "function", "if",
            "import", "in", "instanceof", "let", "new", "null", "return", "super", "switch", "this",
            "throw", "true", "try", "typeof", "var", "void", "while", "with", "yield",
        ],
        CodeTarget::Rust => &[
            "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn",
            "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
            "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
            "unsafe", "use", "where", "while",
        ],
        CodeTarget::Lua => &[
            "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if",
            "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
        ],
    };
    words.contains(&ident)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::blockly::model::BlockCategory;

    fn mk_block(
        ws: &mut BlockWorkspace,
        id: &str,
        kind: &str,
        category: BlockCategory,
        shape: BlockShapeKind,
        fields: Vec<BlockField>,
    ) {
        ws.blocks.insert(
            id.to_owned(),
            BlockInstance {
                id: id.to_owned(),
                kind: kind.to_owned(),
                category,
                shape,
                x: 0.0,
                y: 0.0,
                is_shadow: false,
                collapsed: false,
                disabled: false,
                fields,
                mutator: MutatorState::None,
                value_inputs: BTreeMap::new(),
                shadow_inputs: BTreeMap::new(),
                statement_inputs: BTreeMap::new(),
                next: None,
                parent: None,
                parent_slot: None,
            },
        );
    }

    fn link_next(ws: &mut BlockWorkspace, prev: &str, next: &str) {
        ws.blocks.get_mut(prev).unwrap().next = Some(next.to_owned());
        ws.blocks.get_mut(next).unwrap().parent = Some(prev.to_owned());
    }

    fn link_val(ws: &mut BlockWorkspace, parent: &str, slot: &str, child: &str) {
        ws.blocks
            .get_mut(parent)
            .unwrap()
            .value_inputs
            .insert(slot.to_owned(), child.to_owned());
        ws.blocks.get_mut(child).unwrap().parent = Some(parent.to_owned());
        ws.blocks.get_mut(child).unwrap().parent_slot = Some(slot.to_owned());
    }

    fn link_stmt(ws: &mut BlockWorkspace, parent: &str, mouth: &str, child: &str) {
        ws.blocks
            .get_mut(parent)
            .unwrap()
            .statement_inputs
            .insert(mouth.to_owned(), child.to_owned());
        ws.blocks.get_mut(child).unwrap().parent = Some(parent.to_owned());
        ws.blocks.get_mut(child).unwrap().parent_slot = Some(mouth.to_owned());
    }

    fn f_num(name: &str, value: f64) -> BlockField {
        BlockField::NumberInput {
            name: name.to_owned(),
            value,
            min: None,
            max: None,
            step: None,
        }
    }

    fn f_text(name: &str, value: &str) -> BlockField {
        BlockField::TextInput {
            name: name.to_owned(),
            value: value.to_owned(),
        }
    }

    fn f_dd(name: &str, value: &str) -> BlockField {
        BlockField::Dropdown {
            name: name.to_owned(),
            value: value.to_owned(),
            options: Vec::new(),
        }
    }

    fn f_var(name: &str, var_name: &str) -> BlockField {
        BlockField::Variable {
            name: name.to_owned(),
            var_name: var_name.to_owned(),
        }
    }

    fn f_check(name: &str, checked: bool) -> BlockField {
        BlockField::Checkbox {
            name: name.to_owned(),
            checked,
        }
    }

    fn f_colour(name: &str, hex: &str) -> BlockField {
        BlockField::Colour {
            name: name.to_owned(),
            hex: hex.to_owned(),
        }
    }

    fn build_smart_temp_ws() -> BlockWorkspace {
        let mut ws = BlockWorkspace::new();
        mk_block(&mut ws, "start", "event_when_start", BlockCategory::Events, BlockShapeKind::Hat, vec![]);
        ws.top_blocks.push("start".to_owned());

        mk_block(&mut ws, "set_temp", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "temp")]);
        mk_block(&mut ws, "read_temp", "hw_read_sensor", BlockCategory::Hardware, BlockShapeKind::Value, vec![f_dd("SENSOR", "TEMP_C")]);
        link_val(&mut ws, "set_temp", "VALUE", "read_temp");
        link_next(&mut ws, "start", "set_temp");

        mk_block(&mut ws, "set_hum", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "humidity")]);
        mk_block(&mut ws, "read_hum", "hw_read_sensor", BlockCategory::Hardware, BlockShapeKind::Value, vec![f_dd("SENSOR", "HUMIDITY_PCT")]);
        link_val(&mut ws, "set_hum", "VALUE", "read_hum");
        link_next(&mut ws, "set_temp", "set_hum");

        mk_block(&mut ws, "if_blk", "controls_if", BlockCategory::Logic, BlockShapeKind::Statement, vec![]);
        ws.blocks.get_mut("if_blk").unwrap().mutator = MutatorState::IfMutator {
            else_if_count: 1,
            has_else: true,
        };
        link_next(&mut ws, "set_hum", "if_blk");

        mk_block(&mut ws, "cmp0", "logic_compare", BlockCategory::Logic, BlockShapeKind::Boolean, vec![f_dd("OP", "GT")]);
        mk_block(&mut ws, "vt0", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "temp")]);
        mk_block(&mut ws, "n30", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 30.0)]);
        link_val(&mut ws, "cmp0", "A", "vt0");
        link_val(&mut ws, "cmp0", "B", "n30");
        link_val(&mut ws, "if_blk", "IF0", "cmp0");

        mk_block(&mut ws, "pwm90", "hw_set_pwm", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("PIN", "GPIO18")]);
        mk_block(&mut ws, "n90", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 90.0)]);
        link_val(&mut ws, "pwm90", "DUTY", "n90");
        mk_block(&mut ws, "gpio_hi", "hw_gpio_write", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("PIN", "GPIO27"), f_dd("STATE", "HIGH")]);
        mk_block(&mut ws, "led_red", "hw_set_led", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("LED", "STATUS_LED"), f_check("ON", true), f_colour("COLOUR", "#FF4D4F")]);
        mk_block(&mut ws, "tel0", "hw_send_telemetry", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_text("KEY", "temp_c")]);
        mk_block(&mut ws, "vt_tel", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "temp")]);
        link_val(&mut ws, "tel0", "VALUE", "vt_tel");
        mk_block(&mut ws, "p0", "text_print", BlockCategory::Text, BlockShapeKind::Statement, vec![]);
        mk_block(&mut ws, "t0", "text_literal", BlockCategory::Text, BlockShapeKind::Value, vec![f_text("TEXT", "Fan HIGH: overheat")]);
        link_val(&mut ws, "p0", "TEXT", "t0");
        link_stmt(&mut ws, "if_blk", "DO0", "pwm90");
        link_next(&mut ws, "pwm90", "gpio_hi");
        link_next(&mut ws, "gpio_hi", "led_red");
        link_next(&mut ws, "led_red", "tel0");
        link_next(&mut ws, "tel0", "p0");

        mk_block(&mut ws, "cmp1", "logic_compare", BlockCategory::Logic, BlockShapeKind::Boolean, vec![f_dd("OP", "GTE")]);
        mk_block(&mut ws, "vt1", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "temp")]);
        mk_block(&mut ws, "n24", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 24.0)]);
        link_val(&mut ws, "cmp1", "A", "vt1");
        link_val(&mut ws, "cmp1", "B", "n24");
        link_val(&mut ws, "if_blk", "IF1", "cmp1");
        mk_block(&mut ws, "pwm45", "hw_set_pwm", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("PIN", "GPIO18")]);
        mk_block(&mut ws, "n45", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 45.0)]);
        link_val(&mut ws, "pwm45", "DUTY", "n45");
        link_stmt(&mut ws, "if_blk", "DO1", "pwm45");

        mk_block(&mut ws, "gpio_lo", "hw_gpio_write", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("PIN", "GPIO27"), f_dd("STATE", "LOW")]);
        link_stmt(&mut ws, "if_blk", "ELSE", "gpio_lo");
        ws
    }

    fn build_fibonacci_ws() -> BlockWorkspace {
        let mut ws = BlockWorkspace::new();
        mk_block(&mut ws, "start", "event_when_start", BlockCategory::Events, BlockShapeKind::Hat, vec![]);
        ws.top_blocks.push("start".to_owned());

        mk_block(&mut ws, "set_a", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "a")]);
        mk_block(&mut ws, "n0", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 0.0)]);
        link_val(&mut ws, "set_a", "VALUE", "n0");
        link_next(&mut ws, "start", "set_a");

        mk_block(&mut ws, "set_b", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "b")]);
        mk_block(&mut ws, "n1", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 1.0)]);
        link_val(&mut ws, "set_b", "VALUE", "n1");
        link_next(&mut ws, "set_a", "set_b");

        mk_block(&mut ws, "set_seq", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "seq")]);
        mk_block(&mut ws, "empty_list", "lists_create_with", BlockCategory::Lists, BlockShapeKind::Value, vec![]);
        ws.blocks.get_mut("empty_list").unwrap().mutator = MutatorState::ListCreateMutator { item_count: 0 };
        link_val(&mut ws, "set_seq", "VALUE", "empty_list");
        link_next(&mut ws, "set_b", "set_seq");

        mk_block(&mut ws, "rep", "controls_repeat_ext", BlockCategory::Loops, BlockShapeKind::Statement, vec![]);
        mk_block(&mut ws, "n8", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 8.0)]);
        link_val(&mut ws, "rep", "TIMES", "n8");
        link_next(&mut ws, "set_seq", "rep");

        mk_block(&mut ws, "app", "lists_append", BlockCategory::Lists, BlockShapeKind::Statement, vec![]);
        mk_block(&mut ws, "seq_ref", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "seq")]);
        mk_block(&mut ws, "a_ref", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "a")]);
        link_val(&mut ws, "app", "LIST", "seq_ref");
        link_val(&mut ws, "app", "ITEM", "a_ref");
        link_stmt(&mut ws, "rep", "DO", "app");

        mk_block(&mut ws, "print_seq", "text_print", BlockCategory::Text, BlockShapeKind::Statement, vec![]);
        mk_block(&mut ws, "seq_ref2", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "seq")]);
        link_val(&mut ws, "print_seq", "TEXT", "seq_ref2");
        link_next(&mut ws, "rep", "print_seq");
        ws
    }

    fn build_function_pipeline_ws() -> BlockWorkspace {
        let mut ws = BlockWorkspace::new();
        mk_block(&mut ws, "def_fn", "procedures_defreturn", BlockCategory::Functions, BlockShapeKind::Hat, vec![f_text("NAME", "clamp_scale")]);
        ws.blocks.get_mut("def_fn").unwrap().mutator = MutatorState::ProcedureMutator {
            params: vec!["val".to_owned()],
        };
        ws.top_blocks.push("def_fn".to_owned());

        mk_block(&mut ws, "constrain", "math_constrain", BlockCategory::Math, BlockShapeKind::Value, vec![]);
        mk_block(&mut ws, "add5", "math_arithmetic", BlockCategory::Math, BlockShapeKind::Value, vec![f_dd("OP", "ADD")]);
        mk_block(&mut ws, "mul2", "math_arithmetic", BlockCategory::Math, BlockShapeKind::Value, vec![f_dd("OP", "MULTIPLY")]);
        mk_block(&mut ws, "v_val", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "val")]);
        mk_block(&mut ws, "n2", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 2.0)]);
        mk_block(&mut ws, "n5", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 5.0)]);
        mk_block(&mut ws, "lo0", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 0.0)]);
        mk_block(&mut ws, "hi100", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 100.0)]);
        link_val(&mut ws, "mul2", "A", "v_val");
        link_val(&mut ws, "mul2", "B", "n2");
        link_val(&mut ws, "add5", "A", "mul2");
        link_val(&mut ws, "add5", "B", "n5");
        link_val(&mut ws, "constrain", "VALUE", "add5");
        link_val(&mut ws, "constrain", "LOW", "lo0");
        link_val(&mut ws, "constrain", "HIGH", "hi100");
        link_val(&mut ws, "def_fn", "RETURN", "constrain");

        mk_block(&mut ws, "start", "event_when_start", BlockCategory::Events, BlockShapeKind::Hat, vec![]);
        ws.top_blocks.push("start".to_owned());
        mk_block(&mut ws, "set_res", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "result")]);
        mk_block(&mut ws, "call_fn", "procedures_callreturn", BlockCategory::Functions, BlockShapeKind::Value, vec![f_text("NAME", "clamp_scale")]);
        ws.blocks.get_mut("call_fn").unwrap().mutator = MutatorState::ProcedureMutator {
            params: vec!["val".to_owned()],
        };
        mk_block(&mut ws, "n18", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 18.0)]);
        link_val(&mut ws, "call_fn", "ARG0", "n18");
        link_val(&mut ws, "set_res", "VALUE", "call_fn");
        link_next(&mut ws, "start", "set_res");
        ws
    }

    fn build_playground_ws() -> BlockWorkspace {
        let mut ws = BlockWorkspace::new();
        mk_block(&mut ws, "start", "event_when_start", BlockCategory::Events, BlockShapeKind::Hat, vec![]);
        ws.top_blocks.push("start".to_owned());

        // (12 + 8) * (5 - 2)
        mk_block(&mut ws, "p_expr", "text_print", BlockCategory::Text, BlockShapeKind::Statement, vec![]);
        mk_block(&mut ws, "mul", "math_arithmetic", BlockCategory::Math, BlockShapeKind::Value, vec![f_dd("OP", "MULTIPLY")]);
        mk_block(&mut ws, "add", "math_arithmetic", BlockCategory::Math, BlockShapeKind::Value, vec![f_dd("OP", "ADD")]);
        mk_block(&mut ws, "sub", "math_arithmetic", BlockCategory::Math, BlockShapeKind::Value, vec![f_dd("OP", "MINUS")]);
        mk_block(&mut ws, "n12", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 12.0)]);
        mk_block(&mut ws, "n8", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 8.0)]);
        mk_block(&mut ws, "n5", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 5.0)]);
        mk_block(&mut ws, "n2", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 2.0)]);
        link_val(&mut ws, "add", "A", "n12");
        link_val(&mut ws, "add", "B", "n8");
        link_val(&mut ws, "sub", "A", "n5");
        link_val(&mut ws, "sub", "B", "n2");
        link_val(&mut ws, "mul", "A", "add");
        link_val(&mut ws, "mul", "B", "sub");
        link_val(&mut ws, "p_expr", "TEXT", "mul");
        link_next(&mut ws, "start", "p_expr");

        // Disabled statement should be commented out without breaking next link.
        mk_block(&mut ws, "dis", "text_print", BlockCategory::Text, BlockShapeKind::Statement, vec![]);
        ws.blocks.get_mut("dis").unwrap().disabled = true;
        mk_block(&mut ws, "t_dis", "text_literal", BlockCategory::Text, BlockShapeKind::Value, vec![f_text("TEXT", "skip me")]);
        link_val(&mut ws, "dis", "TEXT", "t_dis");
        link_next(&mut ws, "p_expr", "dis");

        // a + b * c (no redundant parens around b * c)
        mk_block(&mut ws, "p_prec", "text_print", BlockCategory::Text, BlockShapeKind::Statement, vec![]);
        mk_block(&mut ws, "outer_add", "math_arithmetic", BlockCategory::Math, BlockShapeKind::Value, vec![f_dd("OP", "ADD")]);
        mk_block(&mut ws, "inner_mul", "math_arithmetic", BlockCategory::Math, BlockShapeKind::Value, vec![f_dd("OP", "MULTIPLY")]);
        mk_block(&mut ws, "va", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "a")]);
        mk_block(&mut ws, "vb", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "b")]);
        mk_block(&mut ws, "vc", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "c")]);
        link_val(&mut ws, "inner_mul", "A", "vb");
        link_val(&mut ws, "inner_mul", "B", "vc");
        link_val(&mut ws, "outer_add", "A", "va");
        link_val(&mut ws, "outer_add", "B", "inner_mul");
        link_val(&mut ws, "p_prec", "TEXT", "outer_add");
        link_next(&mut ws, "dis", "p_prec");
        ws
    }

    #[test]
    fn empty_workspace_emits_comment_header_in_all_targets() {
        let ws = BlockWorkspace::new();
        assert!(generate_code(&ws, CodeTarget::Python).starts_with("# "));
        assert!(generate_code(&ws, CodeTarget::JavaScript).starts_with("// "));
        assert!(generate_code(&ws, CodeTarget::Rust).starts_with("// "));
        assert!(generate_code(&ws, CodeTarget::Lua).starts_with("-- "));
    }

    #[test]
    fn smart_temp_all_four_targets() {
        let ws = build_smart_temp_ws();

        let py = generate_code(&ws, CodeTarget::Python);
        assert!(py.contains("if temp > 30:"), "{py}");
        assert!(py.contains("elif temp >= 24:"), "{py}");
        assert!(py.contains("    gpio.write(\"GPIO27\", \"HIGH\")"), "{py}");
        assert!(py.contains("    led.set(\"STATUS_LED\", True, \"#FF4D4F\")"), "{py}");

        let js = generate_code(&ws, CodeTarget::JavaScript);
        assert!(js.contains("let temp = hw.readSensor(\"TEMP_C\");"), "{js}");
        assert!(js.contains("} else if (temp >= 24) {"), "{js}");
        assert!(js.contains("  hw.gpioWrite(\"GPIO27\", \"HIGH\");"), "{js}");

        let rs = generate_code(&ws, CodeTarget::Rust);
        assert!(rs.contains("fn main() {"), "{rs}");
        assert!(rs.contains("let mut temp = hw::read_sensor(\"TEMP_C\");"), "{rs}");
        assert!(rs.contains("} else if temp >= 24 {"), "{rs}");
        assert!(rs.contains("        hw::gpio_write(\"GPIO27\", \"HIGH\");"), "{rs}");

        let lua = generate_code(&ws, CodeTarget::Lua);
        assert!(lua.contains("local temp = hw.read_sensor(\"TEMP_C\")"), "{lua}");
        assert!(lua.contains("elseif temp >= 24 then"), "{lua}");
        assert!(lua.contains("  hw.gpio_write(\"GPIO27\", \"HIGH\")"), "{lua}");
        assert!(lua.ends_with("end"), "{lua}");
    }

    #[test]
    fn fibonacci_all_four_targets() {
        let ws = build_fibonacci_ws();
        let py = generate_code(&ws, CodeTarget::Python);
        assert!(py.contains("for _ in range(int(8)):"), "{py}");
        assert!(py.contains("    seq.append(a)"), "{py}");
        assert!(py.contains("print(seq)"), "{py}");

        let js = generate_code(&ws, CodeTarget::JavaScript);
        assert!(js.contains("let seq = [];"), "{js}");
        assert!(js.contains("seq.push(a);"), "{js}");
        assert!(js.contains("console.log(seq);"), "{js}");

        let rs = generate_code(&ws, CodeTarget::Rust);
        assert!(rs.contains("let mut seq = vec![];"), "{rs}");
        assert!(rs.contains("seq.push(a);"), "{rs}");
        assert!(rs.contains("println!"), "{rs}");

        let lua = generate_code(&ws, CodeTarget::Lua);
        assert!(lua.contains("local seq = {}"), "{lua}");
        assert!(lua.contains("table.insert(seq, a)"), "{lua}");
        assert!(lua.contains("print(seq)"), "{lua}");
    }

    #[test]
    fn function_pipeline_hoists_def_before_main() {
        let ws = build_function_pipeline_ws();

        let py = generate_code(&ws, CodeTarget::Python);
        let def_pos = py.find("def clamp_scale(val):").expect("python def");
        let call_pos = py.find("result = clamp_scale(18)").expect("python call");
        assert!(def_pos < call_pos, "{py}");
        assert!(py.contains("val * 2 + 5"), "minimal parens in python: {py}");

        let js = generate_code(&ws, CodeTarget::JavaScript);
        assert!(js.find("function clamp_scale(val)").unwrap() < js.find("let result = clamp_scale(18);").unwrap(), "{js}");

        let rs = generate_code(&ws, CodeTarget::Rust);
        assert!(rs.find("fn clamp_scale(val: f64) -> f64").unwrap() < rs.find("fn main()").unwrap(), "{rs}");
        assert!(rs.contains(".clamp(0, 100)"), "{rs}");

        let lua = generate_code(&ws, CodeTarget::Lua);
        assert!(lua.find("local function clamp_scale(val)").unwrap() < lua.find("local result = clamp_scale(18)").unwrap(), "{lua}");
    }

    #[test]
    fn playground_minimal_parens_and_disabled_comments() {
        let ws = build_playground_ws();

        let py = generate_code(&ws, CodeTarget::Python);
        assert!(py.contains("print((12 + 8) * (5 - 2))"), "{py}");
        assert!(py.contains("print(a + b * c)"), "{py}");
        assert!(py.contains("# print(\"skip me\")"), "{py}");

        let js = generate_code(&ws, CodeTarget::JavaScript);
        assert!(js.contains("console.log((12 + 8) * (5 - 2));"), "{js}");
        assert!(js.contains("console.log(a + b * c);"), "{js}");
        assert!(js.contains("// console.log(\"skip me\");"), "{js}");

        let rs = generate_code(&ws, CodeTarget::Rust);
        assert!(rs.contains("(12 + 8) * (5 - 2)"), "{rs}");
        assert!(rs.contains("a + b * c"), "{rs}");
        assert!(rs.contains("// println!"), "{rs}");

        let lua = generate_code(&ws, CodeTarget::Lua);
        assert!(lua.contains("print((12 + 8) * (5 - 2))"), "{lua}");
        assert!(lua.contains("print(a + b * c)"), "{lua}");
        assert!(lua.contains("-- print(\"skip me\")"), "{lua}");
    }

    #[test]
    fn logic_ops_and_keywords_and_empty_mutator_branches() {
        let mut ws = BlockWorkspace::new();
        mk_block(&mut ws, "p", "text_print", BlockCategory::Text, BlockShapeKind::Statement, vec![]);
        mk_block(&mut ws, "neg", "logic_negate", BlockCategory::Logic, BlockShapeKind::Boolean, vec![]);
        mk_block(&mut ws, "or_b", "logic_operation", BlockCategory::Logic, BlockShapeKind::Boolean, vec![f_dd("OP", "OR")]);
        mk_block(&mut ws, "t", "logic_boolean", BlockCategory::Logic, BlockShapeKind::Boolean, vec![f_dd("BOOL", "TRUE")]);
        mk_block(&mut ws, "f", "logic_boolean", BlockCategory::Logic, BlockShapeKind::Boolean, vec![f_dd("BOOL", "FALSE")]);
        link_val(&mut ws, "or_b", "A", "t");
        link_val(&mut ws, "or_b", "B", "f");
        link_val(&mut ws, "neg", "BOOL", "or_b");
        link_val(&mut ws, "p", "TEXT", "neg");
        ws.top_blocks.push("p".to_owned());

        let py = generate_code(&ws, CodeTarget::Python);
        assert!(py.contains("not (True or False)"), "{py}");
        let js = generate_code(&ws, CodeTarget::JavaScript);
        assert!(js.contains("!(true || false)"), "{js}");
        let rs = generate_code(&ws, CodeTarget::Rust);
        assert!(rs.contains("!(true || false)"), "{rs}");
        let lua = generate_code(&ws, CodeTarget::Lua);
        assert!(lua.contains("not (true or false)"), "{lua}");
    }
}
