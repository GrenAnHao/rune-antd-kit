//! Safe deterministic single-step Blockly interpreter with virtual Raspberry Pi hardware state.
//!
//! Executes all 45 canonical Blockly block kinds via an explicit execution frame stack so
//! [`BlocklyRuntime::step_one`] genuinely advances one statement (or loop header) per call and
//! reports the exact `active_block_id` for live canvas highlighting. Zero `thread_local!`, zero
//! `unsafe`, deterministic seeded xorshift64 PRNG, and strict `max_steps` termination.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::model::{BlockField, BlockInstance, BlockShapeKind, BlockWorkspace, MutatorState};

const DEFAULT_RNG_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const MAX_CALL_DEPTH: usize = 64;
const MAX_EXPR_DEPTH: usize = 128;

/// Dynamic runtime value manipulated by [`BlocklyRuntime`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum BlocklyValue {
    #[default]
    None,
    Number(f64),
    Text(String),
    Bool(bool),
    Colour(String),
    List(Vec<BlocklyValue>),
}

impl BlocklyValue {
    pub fn as_number(&self) -> f64 {
        match self {
            Self::Number(n) => *n,
            Self::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Text(s) => s.trim().parse::<f64>().unwrap_or(0.0),
            _ => 0.0,
        }
    }

    pub fn as_bool(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Number(n) => n.abs() > f64::EPSILON,
            Self::Text(s) => !s.is_empty(),
            Self::List(v) => !v.is_empty(),
            Self::Colour(c) => !c.is_empty(),
            Self::None => false,
        }
    }

    pub fn display_string(&self) -> String {
        match self {
            Self::None => "none".to_owned(),
            Self::Number(n) => {
                if n.is_finite() && (n - n.round()).abs() < 1e-9 && n.abs() < 1e12 {
                    format!("{}", n.round() as i64)
                } else {
                    format!("{n:.2}")
                }
            }
            Self::Text(s) => s.clone(),
            Self::Bool(b) => b.to_string(),
            Self::Colour(c) => c.clone(),
            Self::List(items) => {
                let joined = items
                    .iter()
                    .map(Self::display_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("[{joined}]")
            }
        }
    }
}

/// Simulated Raspberry Pi GPIO, PWM, sensor, LED, and telemetry state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HardwareState {
    pub gpio: BTreeMap<String, bool>,
    pub pwm: BTreeMap<String, f64>,
    pub sensors: BTreeMap<String, f64>,
    pub leds: BTreeMap<String, (bool, String)>,
    pub telemetry: Vec<(String, f64)>,
}

impl Default for HardwareState {
    fn default() -> Self {
        let mut sensors = BTreeMap::new();
        sensors.insert("TEMP_C".to_owned(), 31.5);
        sensors.insert("HUMIDITY_PCT".to_owned(), 58.0);
        sensors.insert("LUX".to_owned(), 420.0);
        sensors.insert("PRESSURE_HPA".to_owned(), 1013.2);
        Self {
            gpio: BTreeMap::new(),
            pwm: BTreeMap::new(),
            sensors,
            leds: BTreeMap::new(),
            telemetry: Vec::new(),
        }
    }
}

/// Lifecycle status of the deterministic interpreter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RuntimeStatus {
    #[default]
    Idle,
    Running,
    Completed,
    StepLimitReached,
    Error,
}

/// Result emitted by [`BlocklyRuntime::step_one`] or [`BlocklyRuntime::run_all`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepResult {
    pub active_block_id: Option<String>,
    pub status: RuntimeStatus,
    pub steps_executed: usize,
}

#[derive(Clone, Debug)]
struct ProcedureDef {
    params: Vec<String>,
    body_start: Option<String>,
    return_input: Option<String>,
}

#[derive(Clone, Debug)]
enum ExecFrame {
    Seq {
        next_block: Option<String>,
    },
    Repeat {
        remaining: usize,
        body_start: Option<String>,
        loop_block_id: String,
    },
    WhileUntil {
        is_until: bool,
        cond_input: Option<String>,
        body_start: Option<String>,
        loop_block_id: String,
    },
    For {
        var_name: String,
        current: f64,
        target: f64,
        step: f64,
        ascending: bool,
        body_start: Option<String>,
        loop_block_id: String,
    },
    ForEach {
        var_name: String,
        items: Vec<BlocklyValue>,
        index: usize,
        body_start: Option<String>,
        loop_block_id: String,
    },
    CallFrame {
        saved_params: Vec<(String, Option<BlocklyValue>)>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FlowSignal {
    None,
    Break,
    Continue,
}

#[derive(Clone, Copy, Debug)]
enum ExecAbort {
    StepLimit,
}

/// Safe deterministic single-step interpreter for [`BlockWorkspace`].
///
/// Uses 0-based indexing with safe clamping for `lists_getIndex`, division-by-zero returning `0.0`,
/// radian trigonometry for `math_single` (`SIN`/`COS`), and non-blocking console logging for
/// `hw_sleep_ms`.
#[derive(Clone, Debug)]
pub struct BlocklyRuntime {
    pub max_steps: usize,
    pub steps_executed: usize,
    pub status: RuntimeStatus,
    pub active_block_id: Option<String>,
    pub variables: BTreeMap<String, BlocklyValue>,
    pub console: Vec<String>,
    pub hardware: HardwareState,
    pub last_error: Option<String>,
    frames: Vec<ExecFrame>,
    procedures: BTreeMap<String, ProcedureDef>,
    rng_state: u64,
    initial_seed: u64,
    loaded: bool,
    call_depth: usize,
    expr_depth: usize,
}

impl Default for BlocklyRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl BlocklyRuntime {
    pub const DEFAULT_MAX_STEPS: usize = 500;

    pub fn new() -> Self {
        Self {
            max_steps: Self::DEFAULT_MAX_STEPS,
            steps_executed: 0,
            status: RuntimeStatus::Idle,
            active_block_id: None,
            variables: BTreeMap::new(),
            console: Vec::new(),
            hardware: HardwareState::default(),
            last_error: None,
            frames: Vec::new(),
            procedures: BTreeMap::new(),
            rng_state: DEFAULT_RNG_SEED,
            initial_seed: DEFAULT_RNG_SEED,
            loaded: false,
            call_depth: 0,
            expr_depth: 0,
        }
    }

    pub fn with_max_steps(mut self, max_steps: usize) -> Self {
        self.max_steps = max_steps.max(1);
        self
    }

    /// Sets the deterministic xorshift64 seed used by `math_random_int`.
    pub fn with_seed(mut self, seed: u64) -> Self {
        let non_zero = if seed == 0 { DEFAULT_RNG_SEED } else { seed };
        self.initial_seed = non_zero;
        self.rng_state = non_zero;
        self
    }

    pub fn reset(&mut self) {
        let sensors = self.hardware.sensors.clone();
        self.steps_executed = 0;
        self.status = RuntimeStatus::Idle;
        self.active_block_id = None;
        self.variables.clear();
        self.console.clear();
        self.hardware = HardwareState {
            sensors,
            ..HardwareState::default()
        };
        self.last_error = None;
        self.frames.clear();
        self.procedures.clear();
        self.rng_state = self.initial_seed;
        self.loaded = false;
        self.call_depth = 0;
        self.expr_depth = 0;
    }

    pub fn load(&mut self, ws: &BlockWorkspace) {
        self.reset();

        let mut start_entries: Vec<String> = Vec::new();
        let mut fallback_entries: Vec<String> = Vec::new();

        for top_id in &ws.top_blocks {
            let Some(block) = ws.blocks.get(top_id.as_str()) else {
                continue;
            };
            if block.is_shadow {
                continue;
            }
            match block.kind.as_str() {
                "procedures_defnoreturn" | "procedures_defreturn" => {
                    if block.disabled {
                        continue;
                    }
                    let name = field_text(block, &["NAME", "PROC_NAME"])
                        .unwrap_or_default()
                        .trim()
                        .to_owned();
                    if name.is_empty() {
                        continue;
                    }
                    let params = match &block.mutator {
                        MutatorState::ProcedureMutator { params } => params.clone(),
                        _ => Vec::new(),
                    };
                    let body_start = first_statement_input(block, &["STACK", "DO"]).map(str::to_owned);
                    let return_input = find_input_id(block, &["RETURN", "VALUE"]);
                    self.procedures.insert(
                        name,
                        ProcedureDef {
                            params,
                            body_start,
                            return_input,
                        },
                    );
                }
                "event_when_start" => {
                    if block.disabled {
                        continue;
                    }
                    if let Some(mouth) = first_statement_input(block, &["DO", "STACK"]) {
                        start_entries.push(mouth.to_owned());
                    }
                    if let Some(next_id) = &block.next {
                        start_entries.push(next_id.clone());
                    }
                }
                "event_every_seconds" | "event_on_gpio_trigger" => {}
                _ if matches!(block.shape, BlockShapeKind::Value | BlockShapeKind::Boolean) => {}
                _ => {
                    fallback_entries.push(top_id.clone());
                }
            }
        }

        let entries = if !start_entries.is_empty() {
            start_entries
        } else {
            fallback_entries
        };

        // Push in reverse so the first entry stack executes first.
        for entry in entries.into_iter().rev() {
            self.frames.push(ExecFrame::Seq {
                next_block: Some(entry),
            });
        }
        self.loaded = true;
    }

    pub fn set_sensor(&mut self, name: impl Into<String>, value: f64) {
        self.hardware.sensors.insert(name.into(), value);
    }

    pub fn step_one(&mut self, ws: &BlockWorkspace) -> StepResult {
        if !self.loaded {
            self.load(ws);
        }
        if matches!(
            self.status,
            RuntimeStatus::Completed | RuntimeStatus::StepLimitReached | RuntimeStatus::Error
        ) {
            return self.current_result();
        }
        if self.frames.is_empty() {
            self.status = RuntimeStatus::Completed;
            return self.current_result();
        }

        let mut skipped_disabled = BTreeSet::new();

        loop {
            let Some(frame) = self.frames.pop() else {
                self.status = RuntimeStatus::Completed;
                return self.current_result();
            };

            match frame {
                ExecFrame::CallFrame { saved_params } => {
                    self.restore_params(saved_params);
                    self.call_depth = self.call_depth.saturating_sub(1);
                    if self.frames.is_empty() {
                        self.status = RuntimeStatus::Completed;
                        return self.current_result();
                    }
                }

                ExecFrame::Seq { next_block } => {
                    let Some(block_id) = next_block else {
                        continue;
                    };
                    let Some(block) = ws.blocks.get(&block_id).cloned() else {
                        continue;
                    };
                    if let Some(after) = block.next.clone() {
                        self.frames.push(ExecFrame::Seq {
                            next_block: Some(after),
                        });
                    }
                    if block.disabled {
                        if !skipped_disabled.insert(block.id.clone()) {
                            self.status = RuntimeStatus::StepLimitReached;
                            return self.current_result();
                        }
                        continue;
                    }
                    if self.steps_executed >= self.max_steps {
                        self.status = RuntimeStatus::StepLimitReached;
                        return self.current_result();
                    }
                    self.active_block_id = Some(block.id.clone());
                    self.steps_executed += 1;
                    self.status = RuntimeStatus::Running;

                    match self.exec_statement_step(ws, &block) {
                        Ok(()) => {
                            if self.frames.is_empty() {
                                self.status = RuntimeStatus::Completed;
                            }
                        }
                        Err(ExecAbort::StepLimit) => {
                            self.status = RuntimeStatus::StepLimitReached;
                        }
                    }
                    return self.current_result();
                }

                ExecFrame::Repeat {
                    remaining,
                    body_start,
                    loop_block_id,
                } => {
                    if self.steps_executed >= self.max_steps {
                        self.active_block_id = Some(loop_block_id);
                        self.status = RuntimeStatus::StepLimitReached;
                        return self.current_result();
                    }
                    self.active_block_id = Some(loop_block_id.clone());
                    self.steps_executed += 1;
                    self.status = RuntimeStatus::Running;

                    if remaining > 0 {
                        self.frames.push(ExecFrame::Repeat {
                            remaining: remaining - 1,
                            body_start: body_start.clone(),
                            loop_block_id,
                        });
                        if let Some(body) = body_start {
                            self.frames.push(ExecFrame::Seq {
                                next_block: Some(body),
                            });
                        }
                    } else if self.frames.is_empty() {
                        self.status = RuntimeStatus::Completed;
                    }
                    return self.current_result();
                }

                ExecFrame::WhileUntil {
                    is_until,
                    cond_input,
                    body_start,
                    loop_block_id,
                } => {
                    if self.steps_executed >= self.max_steps {
                        self.active_block_id = Some(loop_block_id);
                        self.status = RuntimeStatus::StepLimitReached;
                        return self.current_result();
                    }
                    self.active_block_id = Some(loop_block_id.clone());
                    self.steps_executed += 1;
                    self.status = RuntimeStatus::Running;

                    let cond_res = match cond_input.as_deref() {
                        Some(cid) => self.eval_expr(ws, cid),
                        None => Ok(BlocklyValue::Bool(false)),
                    };
                    match cond_res {
                        Ok(val) => {
                            let cond = val.as_bool();
                            let keep_going = if is_until { !cond } else { cond };
                            if keep_going {
                                self.frames.push(ExecFrame::WhileUntil {
                                    is_until,
                                    cond_input,
                                    body_start: body_start.clone(),
                                    loop_block_id,
                                });
                                if let Some(body) = body_start {
                                    self.frames.push(ExecFrame::Seq {
                                        next_block: Some(body),
                                    });
                                }
                            } else if self.frames.is_empty() {
                                self.status = RuntimeStatus::Completed;
                            }
                        }
                        Err(ExecAbort::StepLimit) => {
                            self.status = RuntimeStatus::StepLimitReached;
                        }
                    }
                    return self.current_result();
                }

                ExecFrame::For {
                    var_name,
                    current,
                    target,
                    step,
                    ascending,
                    body_start,
                    loop_block_id,
                } => {
                    if self.steps_executed >= self.max_steps {
                        self.active_block_id = Some(loop_block_id);
                        self.status = RuntimeStatus::StepLimitReached;
                        return self.current_result();
                    }
                    self.active_block_id = Some(loop_block_id.clone());
                    self.steps_executed += 1;
                    self.status = RuntimeStatus::Running;

                    let keep_going = if step.abs() <= f64::EPSILON {
                        false
                    } else if ascending {
                        current <= target + 1e-9
                    } else {
                        current >= target - 1e-9
                    };
                    if keep_going {
                        self.variables
                            .insert(var_name.clone(), BlocklyValue::Number(current));
                        let next_val = if ascending {
                            current + step.abs()
                        } else {
                            current - step.abs()
                        };
                        self.frames.push(ExecFrame::For {
                            var_name,
                            current: next_val,
                            target,
                            step,
                            ascending,
                            body_start: body_start.clone(),
                            loop_block_id,
                        });
                        if let Some(body) = body_start {
                            self.frames.push(ExecFrame::Seq {
                                next_block: Some(body),
                            });
                        }
                    } else if self.frames.is_empty() {
                        self.status = RuntimeStatus::Completed;
                    }
                    return self.current_result();
                }

                ExecFrame::ForEach {
                    var_name,
                    items,
                    index,
                    body_start,
                    loop_block_id,
                } => {
                    if self.steps_executed >= self.max_steps {
                        self.active_block_id = Some(loop_block_id);
                        self.status = RuntimeStatus::StepLimitReached;
                        return self.current_result();
                    }
                    self.active_block_id = Some(loop_block_id.clone());
                    self.steps_executed += 1;
                    self.status = RuntimeStatus::Running;

                    if index < items.len() {
                        self.variables
                            .insert(var_name.clone(), items[index].clone());
                        self.frames.push(ExecFrame::ForEach {
                            var_name,
                            items,
                            index: index + 1,
                            body_start: body_start.clone(),
                            loop_block_id,
                        });
                        if let Some(body) = body_start {
                            self.frames.push(ExecFrame::Seq {
                                next_block: Some(body),
                            });
                        }
                    } else if self.frames.is_empty() {
                        self.status = RuntimeStatus::Completed;
                    }
                    return self.current_result();
                }
            }
        }
    }

    pub fn run_all(&mut self, ws: &BlockWorkspace) -> StepResult {
        self.load(ws);
        loop {
            let res = self.step_one(ws);
            if matches!(
                res.status,
                RuntimeStatus::Completed | RuntimeStatus::StepLimitReached | RuntimeStatus::Error
            ) {
                return res;
            }
        }
    }

    fn current_result(&self) -> StepResult {
        StepResult {
            active_block_id: self.active_block_id.clone(),
            status: self.status,
            steps_executed: self.steps_executed,
        }
    }

    fn exec_statement_step(
        &mut self,
        ws: &BlockWorkspace,
        block: &BlockInstance,
    ) -> Result<(), ExecAbort> {
        match block.kind.as_str() {
            "controls_if" => {
                let (else_if_count, has_else) = if_branch_shape(block);
                let mut matched_body: Option<String> = None;
                for i in 0..=else_if_count {
                    let cond = self.eval_input(ws, block, &[&format!("IF{i}")])?;
                    if cond.as_bool() {
                        matched_body = block.statement_inputs.get(&format!("DO{i}")).cloned();
                        break;
                    }
                }
                if matched_body.is_none() && has_else {
                    matched_body = block.statement_inputs.get("ELSE").cloned();
                }
                if let Some(body) = matched_body {
                    self.frames.push(ExecFrame::Seq {
                        next_block: Some(body),
                    });
                }
            }

            "controls_repeat_ext" => {
                let times_val = if find_input_id(block, &["TIMES", "NUM"]).is_some() {
                    self.eval_input(ws, block, &["TIMES", "NUM"])?.as_number()
                } else {
                    field_number(block, &["TIMES", "NUM"]).unwrap_or(0.0)
                };
                let count = if times_val.is_finite() && times_val > 0.0 {
                    times_val.floor() as usize
                } else {
                    0
                };
                let body_start = first_statement_input(block, &["DO", "STACK"]).map(str::to_owned);
                if count > 0 {
                    self.frames.push(ExecFrame::Repeat {
                        remaining: count - 1,
                        body_start: body_start.clone(),
                        loop_block_id: block.id.clone(),
                    });
                    if let Some(body) = body_start {
                        self.frames.push(ExecFrame::Seq {
                            next_block: Some(body),
                        });
                    }
                }
            }

            "controls_whileUntil" => {
                let mode = field_dropdown(block, &["MODE"]).unwrap_or_else(|| "WHILE".to_owned());
                let is_until = mode.eq_ignore_ascii_case("UNTIL");
                let cond_input = find_input_id(block, &["BOOL", "COND"]);
                let body_start = first_statement_input(block, &["DO", "STACK"]).map(str::to_owned);
                let cond = match cond_input.as_deref() {
                    Some(cid) => self.eval_expr(ws, cid)?.as_bool(),
                    None => false,
                };
                let keep_going = if is_until { !cond } else { cond };
                if keep_going {
                    self.frames.push(ExecFrame::WhileUntil {
                        is_until,
                        cond_input,
                        body_start: body_start.clone(),
                        loop_block_id: block.id.clone(),
                    });
                    if let Some(body) = body_start {
                        self.frames.push(ExecFrame::Seq {
                            next_block: Some(body),
                        });
                    }
                }
            }

            "controls_for" => {
                let var_name = field_var(block, &["VAR"]).unwrap_or_else(|| "i".to_owned());
                let from = self.eval_input(ws, block, &["FROM"])?.as_number();
                let to = self.eval_input(ws, block, &["TO"])?.as_number();
                let raw_step = if find_input_id(block, &["BY", "STEP"]).is_some() {
                    self.eval_input(ws, block, &["BY", "STEP"])?.as_number()
                } else {
                    1.0
                };
                let ascending = from <= to;
                let step = raw_step.abs();
                let body_start = first_statement_input(block, &["DO", "STACK"]).map(str::to_owned);
                if step > f64::EPSILON {
                    self.variables
                        .insert(var_name.clone(), BlocklyValue::Number(from));
                    let next_val = if ascending { from + step } else { from - step };
                    self.frames.push(ExecFrame::For {
                        var_name,
                        current: next_val,
                        target: to,
                        step,
                        ascending,
                        body_start: body_start.clone(),
                        loop_block_id: block.id.clone(),
                    });
                    if let Some(body) = body_start {
                        self.frames.push(ExecFrame::Seq {
                            next_block: Some(body),
                        });
                    }
                }
            }

            "controls_forEach" => {
                let var_name = field_var(block, &["VAR"]).unwrap_or_else(|| "item".to_owned());
                let list_val = self.eval_input(ws, block, &["LIST", "VALUE"])?;
                let items = match list_val {
                    BlocklyValue::List(v) => v,
                    _ => Vec::new(),
                };
                let body_start = first_statement_input(block, &["DO", "STACK"]).map(str::to_owned);
                if !items.is_empty() {
                    self.variables.insert(var_name.clone(), items[0].clone());
                    self.frames.push(ExecFrame::ForEach {
                        var_name,
                        items,
                        index: 1,
                        body_start: body_start.clone(),
                        loop_block_id: block.id.clone(),
                    });
                    if let Some(body) = body_start {
                        self.frames.push(ExecFrame::Seq {
                            next_block: Some(body),
                        });
                    }
                }
            }

            "controls_flow_statements" => {
                let flow = field_dropdown(block, &["FLOW"]).unwrap_or_else(|| "BREAK".to_owned());
                let is_break = flow.eq_ignore_ascii_case("BREAK");
                self.apply_flow_to_frames(is_break);
            }

            "procedures_callnoreturn" => {
                let name = field_text(block, &["NAME", "PROC_NAME"])
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                if let Some(proc_def) = self.procedures.get(&name).cloned() {
                    if self.call_depth >= MAX_CALL_DEPTH {
                        return Err(ExecAbort::StepLimit);
                    }
                    let arg_vals = self.eval_call_args(ws, block, proc_def.params.len())?;
                    let saved_params = self.bind_params(&proc_def.params, arg_vals);
                    self.call_depth += 1;
                    self.frames.push(ExecFrame::CallFrame { saved_params });
                    if let Some(body) = proc_def.body_start {
                        self.frames.push(ExecFrame::Seq {
                            next_block: Some(body),
                        });
                    }
                }
            }

            _ => {
                let _ = self.exec_simple_statement(ws, block)?;
            }
        }
        Ok(())
    }

    fn exec_simple_statement(
        &mut self,
        ws: &BlockWorkspace,
        block: &BlockInstance,
    ) -> Result<FlowSignal, ExecAbort> {
        match block.kind.as_str() {
            "event_when_start" => {}

            "event_broadcast" => {
                let msg = if find_input_id(block, &["MESSAGE", "MSG", "EVENT"]).is_some() {
                    self.eval_input(ws, block, &["MESSAGE", "MSG", "EVENT"])?
                        .display_string()
                } else {
                    field_text(block, &["MESSAGE", "MSG", "EVENT", "NAME"]).unwrap_or_default()
                };
                self.console.push(format!("broadcast: {msg}"));
            }

            "variables_set" => {
                let var = field_var(block, &["VAR"]).unwrap_or_else(|| "item".to_owned());
                let val = self.eval_input(ws, block, &["VALUE", "VAL"])?;
                self.variables.insert(var, val);
            }

            "math_change" => {
                let var = field_var(block, &["VAR"]).unwrap_or_else(|| "item".to_owned());
                let delta = if find_input_id(block, &["DELTA", "VALUE"]).is_some() {
                    self.eval_input(ws, block, &["DELTA", "VALUE"])?.as_number()
                } else {
                    1.0
                };
                let cur = self
                    .variables
                    .get(&var)
                    .map(BlocklyValue::as_number)
                    .unwrap_or(0.0);
                self.variables.insert(var, BlocklyValue::Number(cur + delta));
            }

            "text_print" => {
                let val = self.eval_input(ws, block, &["TEXT", "VALUE"])?;
                self.console.push(val.display_string());
            }

            "lists_append" => {
                let item = self.eval_input(ws, block, &["ITEM", "VALUE"])?;
                let target_var = resolve_list_var_name(ws, block);
                if let Some(var_name) = target_var {
                    let entry = self
                        .variables
                        .entry(var_name)
                        .or_insert_with(|| BlocklyValue::List(Vec::new()));
                    match entry {
                        BlocklyValue::List(v) => v.push(item),
                        other => *other = BlocklyValue::List(vec![item]),
                    }
                }
            }

            "hw_gpio_write" => {
                let pin = field_dropdown(block, &["PIN"]).unwrap_or_else(|| "GPIO27".to_owned());
                let is_high = if find_input_id(block, &["STATE", "VALUE"]).is_some() {
                    let v = self.eval_input(ws, block, &["STATE", "VALUE"])?;
                    match v {
                        BlocklyValue::Text(s) => parse_bool_str(&s),
                        other => other.as_bool(),
                    }
                } else {
                    field_dropdown(block, &["STATE", "VALUE"])
                        .map(|s| parse_bool_str(&s))
                        .unwrap_or(false)
                };
                self.hardware.gpio.insert(pin, is_high);
            }

            "hw_set_pwm" => {
                let pin = field_dropdown(block, &["PIN"]).unwrap_or_else(|| "GPIO18".to_owned());
                let duty = if find_input_id(block, &["DUTY", "VALUE", "PWM"]).is_some() {
                    self.eval_input(ws, block, &["DUTY", "VALUE", "PWM"])?
                        .as_number()
                } else {
                    field_number(block, &["DUTY", "VALUE", "PWM"]).unwrap_or(0.0)
                };
                let clamped = if duty.is_finite() {
                    duty.clamp(0.0, 100.0)
                } else {
                    0.0
                };
                self.hardware.pwm.insert(pin, clamped);
            }

            "hw_set_led" => {
                let led =
                    field_dropdown(block, &["LED"]).unwrap_or_else(|| "STATUS_LED".to_owned());
                let on = field_checkbox(block, &["ON", "ENABLED", "STATE"]).unwrap_or(true);
                let colour = if find_input_id(block, &["COLOUR", "COLOR"]).is_some() {
                    self.eval_input(ws, block, &["COLOUR", "COLOR"])?
                        .display_string()
                } else {
                    field_colour(block, &["COLOUR", "COLOR"])
                        .unwrap_or_else(|| "#1677FF".to_owned())
                };
                self.hardware.leds.insert(led, (on, colour));
            }

            "hw_sleep_ms" => {
                let ms = if find_input_id(block, &["MS", "DURATION", "TIME"]).is_some() {
                    self.eval_input(ws, block, &["MS", "DURATION", "TIME"])?
                        .as_number()
                } else {
                    field_number(block, &["MS", "DURATION", "TIME"]).unwrap_or(0.0)
                };
                let safe_ms = if ms.is_finite() && ms > 0.0 { ms } else { 0.0 };
                self.console
                    .push(format!("sleep {} ms", BlocklyValue::Number(safe_ms).display_string()));
            }

            "hw_send_telemetry" => {
                let key = if find_input_id(block, &["KEY", "METRIC", "NAME"]).is_some() {
                    self.eval_input(ws, block, &["KEY", "METRIC", "NAME"])?
                        .display_string()
                } else {
                    field_text(block, &["KEY", "METRIC", "NAME"])
                        .unwrap_or_else(|| "metric".to_owned())
                };
                let val = self.eval_input(ws, block, &["VALUE", "VAL"])?.as_number();
                self.hardware.telemetry.push((key, val));
            }

            "controls_flow_statements" => {
                let flow = field_dropdown(block, &["FLOW"]).unwrap_or_else(|| "BREAK".to_owned());
                return Ok(if flow.eq_ignore_ascii_case("BREAK") {
                    FlowSignal::Break
                } else {
                    FlowSignal::Continue
                });
            }

            _ => {}
        }
        Ok(FlowSignal::None)
    }

    fn apply_flow_to_frames(&mut self, is_break: bool) {
        while let Some(top) = self.frames.pop() {
            match top {
                ExecFrame::CallFrame { saved_params } => {
                    // Do not escape past the current function boundary.
                    self.frames.push(ExecFrame::CallFrame { saved_params });
                    break;
                }
                ExecFrame::Repeat { .. }
                | ExecFrame::WhileUntil { .. }
                | ExecFrame::For { .. }
                | ExecFrame::ForEach { .. } => {
                    if !is_break {
                        self.frames.push(top);
                    }
                    break;
                }
                ExecFrame::Seq { .. } => {}
            }
        }
    }

    /// Evaluates a procedure call with return value synchronously inside an expression while
    /// enforcing step and call-depth limits and scoping parameters cleanly.
    fn eval_procedure_return(
        &mut self,
        ws: &BlockWorkspace,
        block: &BlockInstance,
    ) -> Result<BlocklyValue, ExecAbort> {
        let name = field_text(block, &["NAME", "PROC_NAME"])
            .unwrap_or_default()
            .trim()
            .to_owned();
        let Some(proc_def) = self.procedures.get(&name).cloned() else {
            return Ok(BlocklyValue::None);
        };
        if self.call_depth >= MAX_CALL_DEPTH {
            return Err(ExecAbort::StepLimit);
        }
        let arg_vals = self.eval_call_args(ws, block, proc_def.params.len())?;
        let saved_params = self.bind_params(&proc_def.params, arg_vals);
        self.call_depth += 1;

        let body_res = if let Some(body) = proc_def.body_start.as_deref() {
            self.exec_chain_sync(ws, body).map(|_| ())
        } else {
            Ok(())
        };

        let ret_res = body_res.and_then(|()| match proc_def.return_input.as_deref() {
            Some(rid) => self.eval_expr(ws, rid),
            None => Ok(BlocklyValue::None),
        });

        self.restore_params(saved_params);
        self.call_depth = self.call_depth.saturating_sub(1);
        ret_res
    }

    fn exec_chain_sync(&mut self, ws: &BlockWorkspace, start_id: &str) -> Result<FlowSignal, ExecAbort> {
        let mut cur = Some(start_id.to_owned());
        while let Some(id) = cur {
            let Some(block) = ws.blocks.get(&id).cloned() else {
                break;
            };
            cur = block.next.clone();
            if block.disabled {
                continue;
            }
            if self.steps_executed >= self.max_steps {
                return Err(ExecAbort::StepLimit);
            }
            self.steps_executed += 1;
            self.active_block_id = Some(block.id.clone());

            let signal = match block.kind.as_str() {
                "controls_if" => {
                    let (else_if_count, has_else) = if_branch_shape(&block);
                    let mut chosen = None;
                    for i in 0..=else_if_count {
                        if self.eval_input(ws, &block, &[&format!("IF{i}")])?.as_bool() {
                            chosen = block.statement_inputs.get(&format!("DO{i}")).cloned();
                            break;
                        }
                    }
                    if chosen.is_none() && has_else {
                        chosen = block.statement_inputs.get("ELSE").cloned();
                    }
                    if let Some(body) = chosen {
                        self.exec_chain_sync(ws, &body)?
                    } else {
                        FlowSignal::None
                    }
                }
                "controls_repeat_ext" => {
                    let times_val = if find_input_id(&block, &["TIMES", "NUM"]).is_some() {
                        self.eval_input(ws, &block, &["TIMES", "NUM"])?.as_number()
                    } else {
                        field_number(&block, &["TIMES", "NUM"]).unwrap_or(0.0)
                    };
                    let count = if times_val.is_finite() && times_val > 0.0 {
                        times_val.floor() as usize
                    } else {
                        0
                    };
                    let body = first_statement_input(&block, &["DO", "STACK"]).map(str::to_owned);
                    for _ in 0..count {
                        if self.steps_executed >= self.max_steps {
                            return Err(ExecAbort::StepLimit);
                        }
                        if let Some(b) = body.as_deref() {
                            match self.exec_chain_sync(ws, b)? {
                                FlowSignal::Break => break,
                                FlowSignal::Continue | FlowSignal::None => {}
                            }
                        } else {
                            self.steps_executed += 1;
                        }
                    }
                    FlowSignal::None
                }
                "controls_whileUntil" => {
                    let mode =
                        field_dropdown(&block, &["MODE"]).unwrap_or_else(|| "WHILE".to_owned());
                    let is_until = mode.eq_ignore_ascii_case("UNTIL");
                    let cond_input = find_input_id(&block, &["BOOL", "COND"]);
                    let body = first_statement_input(&block, &["DO", "STACK"]).map(str::to_owned);
                    loop {
                        if self.steps_executed >= self.max_steps {
                            return Err(ExecAbort::StepLimit);
                        }
                        self.steps_executed += 1;
                        let cond = match cond_input.as_deref() {
                            Some(cid) => self.eval_expr(ws, cid)?.as_bool(),
                            None => false,
                        };
                        if (is_until && cond) || (!is_until && !cond) {
                            break;
                        }
                        if let Some(b) = body.as_deref() {
                            match self.exec_chain_sync(ws, b)? {
                                FlowSignal::Break => break,
                                FlowSignal::Continue | FlowSignal::None => {}
                            }
                        }
                    }
                    FlowSignal::None
                }
                "controls_for" => {
                    let var = field_var(&block, &["VAR"]).unwrap_or_else(|| "i".to_owned());
                    let from = self.eval_input(ws, &block, &["FROM"])?.as_number();
                    let to = self.eval_input(ws, &block, &["TO"])?.as_number();
                    let step = if find_input_id(&block, &["BY", "STEP"]).is_some() {
                        self.eval_input(ws, &block, &["BY", "STEP"])?.as_number().abs()
                    } else {
                        1.0
                    };
                    let ascending = from <= to;
                    let body = first_statement_input(&block, &["DO", "STACK"]).map(str::to_owned);
                    let mut v = from;
                    while step > f64::EPSILON
                        && if ascending {
                            v <= to + 1e-9
                        } else {
                            v >= to - 1e-9
                        }
                    {
                        if self.steps_executed >= self.max_steps {
                            return Err(ExecAbort::StepLimit);
                        }
                        self.variables.insert(var.clone(), BlocklyValue::Number(v));
                        if let Some(b) = body.as_deref() {
                            match self.exec_chain_sync(ws, b)? {
                                FlowSignal::Break => break,
                                FlowSignal::Continue | FlowSignal::None => {}
                            }
                        } else {
                            self.steps_executed += 1;
                        }
                        v = if ascending { v + step } else { v - step };
                    }
                    FlowSignal::None
                }
                "controls_forEach" => {
                    let var = field_var(&block, &["VAR"]).unwrap_or_else(|| "item".to_owned());
                    let list = match self.eval_input(ws, &block, &["LIST", "VALUE"])? {
                        BlocklyValue::List(v) => v,
                        _ => Vec::new(),
                    };
                    let body = first_statement_input(&block, &["DO", "STACK"]).map(str::to_owned);
                    for item in list {
                        if self.steps_executed >= self.max_steps {
                            return Err(ExecAbort::StepLimit);
                        }
                        self.variables.insert(var.clone(), item);
                        if let Some(b) = body.as_deref() {
                            match self.exec_chain_sync(ws, b)? {
                                FlowSignal::Break => break,
                                FlowSignal::Continue | FlowSignal::None => {}
                            }
                        } else {
                            self.steps_executed += 1;
                        }
                    }
                    FlowSignal::None
                }
                "procedures_callnoreturn" => {
                    let name = field_text(&block, &["NAME", "PROC_NAME"])
                        .unwrap_or_default()
                        .trim()
                        .to_owned();
                    if let Some(proc_def) = self.procedures.get(&name).cloned() {
                        if self.call_depth >= MAX_CALL_DEPTH {
                            return Err(ExecAbort::StepLimit);
                        }
                        let args = self.eval_call_args(ws, &block, proc_def.params.len())?;
                        let saved = self.bind_params(&proc_def.params, args);
                        self.call_depth += 1;
                        let res = if let Some(b) = proc_def.body_start.as_deref() {
                            self.exec_chain_sync(ws, b).map(|_| ())
                        } else {
                            Ok(())
                        };
                        self.restore_params(saved);
                        self.call_depth = self.call_depth.saturating_sub(1);
                        res?;
                    }
                    FlowSignal::None
                }
                _ => self.exec_simple_statement(ws, &block)?,
            };

            if signal != FlowSignal::None {
                return Ok(signal);
            }
        }
        Ok(FlowSignal::None)
    }

    fn eval_call_args(
        &mut self,
        ws: &BlockWorkspace,
        block: &BlockInstance,
        param_count: usize,
    ) -> Result<Vec<BlocklyValue>, ExecAbort> {
        let count = param_count.max(max_indexed_input_count(block, "ARG"));
        let mut args = Vec::with_capacity(count);
        for i in 0..count {
            let slot = format!("ARG{i}");
            args.push(self.eval_input(ws, block, &[&slot])?);
        }
        Ok(args)
    }

    fn bind_params(
        &mut self,
        params: &[String],
        args: Vec<BlocklyValue>,
    ) -> Vec<(String, Option<BlocklyValue>)> {
        let mut saved = Vec::with_capacity(params.len());
        for (idx, param) in params.iter().enumerate() {
            let prev = self.variables.get(param).cloned();
            saved.push((param.clone(), prev));
            let val = args.get(idx).cloned().unwrap_or(BlocklyValue::None);
            self.variables.insert(param.clone(), val);
        }
        saved
    }

    fn restore_params(&mut self, saved: Vec<(String, Option<BlocklyValue>)>) {
        for (name, prev) in saved {
            match prev {
                Some(val) => {
                    self.variables.insert(name, val);
                }
                None => {
                    self.variables.remove(&name);
                }
            }
        }
    }

    fn eval_input(
        &mut self,
        ws: &BlockWorkspace,
        parent: &BlockInstance,
        names: &[&str],
    ) -> Result<BlocklyValue, ExecAbort> {
        if let Some(child_id) = find_input_id(parent, names) {
            self.eval_expr(ws, &child_id)
        } else {
            Ok(BlocklyValue::None)
        }
    }

    fn eval_expr(&mut self, ws: &BlockWorkspace, id: &str) -> Result<BlocklyValue, ExecAbort> {
        if self.expr_depth >= MAX_EXPR_DEPTH {
            return Err(ExecAbort::StepLimit);
        }
        let Some(block) = ws.blocks.get(id).cloned() else {
            return Ok(BlocklyValue::None);
        };
        if block.disabled {
            return Ok(BlocklyValue::None);
        }
        self.expr_depth += 1;
        let result = self.eval_expr_inner(ws, &block);
        self.expr_depth -= 1;
        result
    }

    fn eval_expr_inner(
        &mut self,
        ws: &BlockWorkspace,
        block: &BlockInstance,
    ) -> Result<BlocklyValue, ExecAbort> {
        match block.kind.as_str() {
            "math_number" => Ok(BlocklyValue::Number(
                field_number(block, &["NUM", "VALUE"]).unwrap_or(0.0),
            )),

            "math_arithmetic" => {
                let op = field_dropdown(block, &["OP"]).unwrap_or_else(|| "ADD".to_owned());
                let a = self.eval_input(ws, block, &["A"])?.as_number();
                let b = self.eval_input(ws, block, &["B"])?.as_number();
                let val = match op.to_ascii_uppercase().as_str() {
                    "ADD" => a + b,
                    "MINUS" => a - b,
                    "MULTIPLY" => a * b,
                    "DIVIDE" => {
                        if b.abs() <= f64::EPSILON {
                            0.0
                        } else {
                            a / b
                        }
                    }
                    "POWER" => {
                        let p = a.powf(b);
                        if p.is_finite() { p } else { 0.0 }
                    }
                    _ => a + b,
                };
                Ok(BlocklyValue::Number(if val.is_finite() { val } else { 0.0 }))
            }

            "math_single" => {
                let op = field_dropdown(block, &["OP"]).unwrap_or_else(|| "ABS".to_owned());
                let n = self.eval_input(ws, block, &["NUM", "A"])?.as_number();
                let val = match op.to_ascii_uppercase().as_str() {
                    "ROOT" => {
                        if n < 0.0 {
                            0.0
                        } else {
                            n.sqrt()
                        }
                    }
                    "ABS" => n.abs(),
                    "NEG" => -n,
                    "ROUND" => n.round(),
                    "SIN" => n.sin(),
                    "COS" => n.cos(),
                    _ => n,
                };
                Ok(BlocklyValue::Number(if val.is_finite() { val } else { 0.0 }))
            }

            "math_modulo" => {
                let a = self.eval_input(ws, block, &["DIVIDEND", "A"])?.as_number();
                let b = self.eval_input(ws, block, &["DIVISOR", "B"])?.as_number();
                let val = if b.abs() <= f64::EPSILON { 0.0 } else { a % b };
                Ok(BlocklyValue::Number(if val.is_finite() { val } else { 0.0 }))
            }

            "math_constrain" => {
                let val = self
                    .eval_input(ws, block, &["VALUE", "VAL", "NUM"])?
                    .as_number();
                let low = self.eval_input(ws, block, &["LOW", "MIN"])?.as_number();
                let high = self.eval_input(ws, block, &["HIGH", "MAX"])?.as_number();
                let (lo, hi) = if low <= high { (low, high) } else { (high, low) };
                Ok(BlocklyValue::Number(val.clamp(lo, hi)))
            }

            "math_random_int" => {
                let from = self
                    .eval_input(ws, block, &["FROM", "MIN"])?
                    .as_number()
                    .round() as i64;
                let to = self
                    .eval_input(ws, block, &["TO", "MAX"])?
                    .as_number()
                    .round() as i64;
                let (lo, hi) = if from <= to { (from, to) } else { (to, from) };
                let span = (hi as i128 - lo as i128 + 1).max(1) as u64;
                let next = self.next_u64();
                let val = lo as i128 + (next % span) as i128;
                Ok(BlocklyValue::Number(val as f64))
            }

            "colour_picker" => Ok(BlocklyValue::Colour(
                field_colour(block, &["COLOUR", "COLOR"]).unwrap_or_else(|| "#1677FF".to_owned()),
            )),

            "logic_boolean" => Ok(BlocklyValue::Bool(field_bool(block, &["BOOL"]).unwrap_or(false))),

            "logic_compare" => {
                let op = field_dropdown(block, &["OP"]).unwrap_or_else(|| "EQ".to_owned());
                let a = self.eval_input(ws, block, &["A"])?;
                let b = self.eval_input(ws, block, &["B"])?;
                let res = match op.to_ascii_uppercase().as_str() {
                    "EQ" => values_equal(&a, &b),
                    "NEQ" => !values_equal(&a, &b),
                    "LT" => a.as_number() < b.as_number() - 1e-9,
                    "LTE" => a.as_number() <= b.as_number() + 1e-9,
                    "GT" => a.as_number() > b.as_number() + 1e-9,
                    "GTE" => a.as_number() >= b.as_number() - 1e-9,
                    _ => values_equal(&a, &b),
                };
                Ok(BlocklyValue::Bool(res))
            }

            "logic_operation" => {
                let op = field_dropdown(block, &["OP"]).unwrap_or_else(|| "AND".to_owned());
                let a = self.eval_input(ws, block, &["A"])?.as_bool();
                if op.eq_ignore_ascii_case("OR") {
                    if a {
                        Ok(BlocklyValue::Bool(true))
                    } else {
                        Ok(BlocklyValue::Bool(
                            self.eval_input(ws, block, &["B"])?.as_bool(),
                        ))
                    }
                } else if !a {
                    Ok(BlocklyValue::Bool(false))
                } else {
                    Ok(BlocklyValue::Bool(
                        self.eval_input(ws, block, &["B"])?.as_bool(),
                    ))
                }
            }

            "logic_negate" => Ok(BlocklyValue::Bool(
                !self.eval_input(ws, block, &["BOOL", "A"])?.as_bool(),
            )),

            "logic_ternary" => {
                if self.eval_input(ws, block, &["IF"])?.as_bool() {
                    self.eval_input(ws, block, &["THEN"])
                } else {
                    self.eval_input(ws, block, &["ELSE"])
                }
            }

            "text_literal" => Ok(BlocklyValue::Text(
                field_text(block, &["TEXT", "VALUE"]).unwrap_or_default(),
            )),

            "text_join" => {
                let count = match &block.mutator {
                    MutatorState::TextJoinMutator { item_count } => *item_count,
                    _ => max_indexed_input_count(block, "ADD"),
                };
                let mut out = String::new();
                for i in 0..count {
                    let v = self.eval_input(ws, block, &[&format!("ADD{i}")])?;
                    if !matches!(v, BlocklyValue::None) {
                        out.push_str(&v.display_string());
                    }
                }
                Ok(BlocklyValue::Text(out))
            }

            "text_length" => {
                let val = self.eval_input(ws, block, &["VALUE", "TEXT"])?;
                let len = match val {
                    BlocklyValue::Text(s) => s.chars().count(),
                    BlocklyValue::List(v) => v.len(),
                    BlocklyValue::None => 0,
                    other => other.display_string().chars().count(),
                };
                Ok(BlocklyValue::Number(len as f64))
            }

            "text_changeCase" => {
                let case =
                    field_dropdown(block, &["CASE"]).unwrap_or_else(|| "UPPERCASE".to_owned());
                let text = self
                    .eval_input(ws, block, &["TEXT", "VALUE"])?
                    .display_string();
                let out = match case.to_ascii_uppercase().as_str() {
                    "UPPERCASE" => text.to_uppercase(),
                    "LOWERCASE" => text.to_lowercase(),
                    "TITLECASE" => to_title_case(&text),
                    _ => text,
                };
                Ok(BlocklyValue::Text(out))
            }

            "lists_create_with" => {
                let count = match &block.mutator {
                    MutatorState::ListCreateMutator { item_count } => *item_count,
                    _ => max_indexed_input_count(block, "ADD"),
                };
                let mut items = Vec::with_capacity(count);
                for i in 0..count {
                    items.push(self.eval_input(ws, block, &[&format!("ADD{i}")])?);
                }
                Ok(BlocklyValue::List(items))
            }

            "lists_length" => {
                let val = self.eval_input(ws, block, &["VALUE", "LIST"])?;
                let len = match val {
                    BlocklyValue::List(v) => v.len(),
                    BlocklyValue::Text(s) => s.chars().count(),
                    _ => 0,
                };
                Ok(BlocklyValue::Number(len as f64))
            }

            "lists_getIndex" => {
                // 0-based safe clamp indexing.
                let val = self.eval_input(ws, block, &["VALUE", "LIST"])?;
                let at = self.eval_input(ws, block, &["AT", "INDEX"])?.as_number();
                if let BlocklyValue::List(items) = val {
                    if items.is_empty() {
                        Ok(BlocklyValue::None)
                    } else {
                        let max_idx = (items.len() - 1) as isize;
                        let raw = if at.is_finite() { at.round() as isize } else { 0 };
                        let idx = raw.clamp(0, max_idx) as usize;
                        Ok(items[idx].clone())
                    }
                } else {
                    Ok(BlocklyValue::None)
                }
            }

            "variables_get" => {
                let var = field_var(block, &["VAR"]).unwrap_or_else(|| "item".to_owned());
                Ok(self
                    .variables
                    .get(&var)
                    .cloned()
                    .unwrap_or(BlocklyValue::None))
            }

            "procedures_callreturn" => self.eval_procedure_return(ws, block),

            "hw_gpio_read" => {
                let pin = field_dropdown(block, &["PIN"]).unwrap_or_else(|| "GPIO17".to_owned());
                Ok(BlocklyValue::Bool(
                    self.hardware.gpio.get(&pin).copied().unwrap_or(false),
                ))
            }

            "hw_read_sensor" => {
                let sensor =
                    field_dropdown(block, &["SENSOR"]).unwrap_or_else(|| "TEMP_C".to_owned());
                Ok(BlocklyValue::Number(
                    self.hardware.sensors.get(&sensor).copied().unwrap_or(0.0),
                ))
            }

            _ => Ok(BlocklyValue::None),
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = if x == 0 { DEFAULT_RNG_SEED } else { x };
        self.rng_state
    }
}

fn values_equal(a: &BlocklyValue, b: &BlocklyValue) -> bool {
    match (a, b) {
        (BlocklyValue::None, BlocklyValue::None) => true,
        (BlocklyValue::Number(x), BlocklyValue::Number(y)) => (x - y).abs() < 1e-9,
        (BlocklyValue::Bool(x), BlocklyValue::Bool(y)) => x == y,
        (BlocklyValue::Text(x), BlocklyValue::Text(y)) => x == y,
        (BlocklyValue::Colour(x), BlocklyValue::Colour(y)) => x.eq_ignore_ascii_case(y),
        (BlocklyValue::List(xs), BlocklyValue::List(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys.iter()).all(|(x, y)| values_equal(x, y))
        }
        _ => false,
    }
}

fn to_title_case(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut start_word = true;
    for ch in input.chars() {
        if ch.is_alphanumeric() {
            if start_word {
                for uc in ch.to_uppercase() {
                    out.push(uc);
                }
                start_word = false;
            } else {
                for lc in ch.to_lowercase() {
                    out.push(lc);
                }
            }
        } else {
            out.push(ch);
            start_word = true;
        }
    }
    out
}

fn resolve_list_var_name(ws: &BlockWorkspace, block: &BlockInstance) -> Option<String> {
    if let Some(var) = field_var(block, &["VAR", "LIST"]) {
        return Some(var);
    }
    let list_id = find_input_id(block, &["LIST", "VALUE"])?;
    let list_block = ws.blocks.get(&list_id)?;
    if list_block.kind == "variables_get" {
        return field_var(list_block, &["VAR"]);
    }
    None
}

fn find_input_id(block: &BlockInstance, names: &[&str]) -> Option<String> {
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

fn first_statement_input<'a>(block: &'a BlockInstance, names: &[&str]) -> Option<&'a str> {
    for name in names {
        if let Some(id) = block.statement_inputs.get(*name) {
            return Some(id.as_str());
        }
    }
    block.statement_inputs.values().next().map(String::as_str)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blockly::model::BlockCategory;

    fn mk(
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

    fn build_fibonacci_ws() -> BlockWorkspace {
        let mut ws = BlockWorkspace::new();
        mk(&mut ws, "start", "event_when_start", BlockCategory::Events, BlockShapeKind::Hat, vec![]);
        ws.top_blocks.push("start".to_owned());

        mk(&mut ws, "set_a", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "a")]);
        mk(&mut ws, "n0", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 0.0)]);
        link_val(&mut ws, "set_a", "VALUE", "n0");
        link_next(&mut ws, "start", "set_a");

        mk(&mut ws, "set_b", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "b")]);
        mk(&mut ws, "n1", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 1.0)]);
        link_val(&mut ws, "set_b", "VALUE", "n1");
        link_next(&mut ws, "set_a", "set_b");

        mk(&mut ws, "set_seq", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "seq")]);
        mk(&mut ws, "empty_list", "lists_create_with", BlockCategory::Lists, BlockShapeKind::Value, vec![]);
        ws.blocks.get_mut("empty_list").unwrap().mutator = MutatorState::ListCreateMutator { item_count: 0 };
        link_val(&mut ws, "set_seq", "VALUE", "empty_list");
        link_next(&mut ws, "set_b", "set_seq");

        mk(&mut ws, "rep", "controls_repeat_ext", BlockCategory::Loops, BlockShapeKind::Statement, vec![]);
        mk(&mut ws, "n8", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 8.0)]);
        link_val(&mut ws, "rep", "TIMES", "n8");
        link_next(&mut ws, "set_seq", "rep");

        mk(&mut ws, "app", "lists_append", BlockCategory::Lists, BlockShapeKind::Statement, vec![]);
        mk(&mut ws, "seq_ref", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "seq")]);
        mk(&mut ws, "a_ref0", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "a")]);
        link_val(&mut ws, "app", "LIST", "seq_ref");
        link_val(&mut ws, "app", "ITEM", "a_ref0");
        link_stmt(&mut ws, "rep", "DO", "app");

        mk(&mut ws, "set_next", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "next_val")]);
        mk(&mut ws, "add_ab", "math_arithmetic", BlockCategory::Math, BlockShapeKind::Value, vec![f_dd("OP", "ADD")]);
        mk(&mut ws, "a_ref1", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "a")]);
        mk(&mut ws, "b_ref1", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "b")]);
        link_val(&mut ws, "add_ab", "A", "a_ref1");
        link_val(&mut ws, "add_ab", "B", "b_ref1");
        link_val(&mut ws, "set_next", "VALUE", "add_ab");
        link_next(&mut ws, "app", "set_next");

        mk(&mut ws, "move_a", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "a")]);
        mk(&mut ws, "b_ref2", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "b")]);
        link_val(&mut ws, "move_a", "VALUE", "b_ref2");
        link_next(&mut ws, "set_next", "move_a");

        mk(&mut ws, "move_b", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "b")]);
        mk(&mut ws, "nv_ref", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "next_val")]);
        link_val(&mut ws, "move_b", "VALUE", "nv_ref");
        link_next(&mut ws, "move_a", "move_b");

        mk(&mut ws, "print_seq", "text_print", BlockCategory::Text, BlockShapeKind::Statement, vec![]);
        mk(&mut ws, "seq_ref2", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "seq")]);
        link_val(&mut ws, "print_seq", "TEXT", "seq_ref2");
        link_next(&mut ws, "rep", "print_seq");
        ws
    }

    fn build_smart_temp_ws() -> BlockWorkspace {
        let mut ws = BlockWorkspace::new();
        mk(&mut ws, "start", "event_when_start", BlockCategory::Events, BlockShapeKind::Hat, vec![]);
        ws.top_blocks.push("start".to_owned());

        mk(&mut ws, "set_temp", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "temp")]);
        mk(&mut ws, "read_temp", "hw_read_sensor", BlockCategory::Hardware, BlockShapeKind::Value, vec![f_dd("SENSOR", "TEMP_C")]);
        link_val(&mut ws, "set_temp", "VALUE", "read_temp");
        link_next(&mut ws, "start", "set_temp");

        mk(&mut ws, "set_hum", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "humidity")]);
        mk(&mut ws, "read_hum", "hw_read_sensor", BlockCategory::Hardware, BlockShapeKind::Value, vec![f_dd("SENSOR", "HUMIDITY_PCT")]);
        link_val(&mut ws, "set_hum", "VALUE", "read_hum");
        link_next(&mut ws, "set_temp", "set_hum");

        mk(&mut ws, "if_blk", "controls_if", BlockCategory::Logic, BlockShapeKind::Statement, vec![]);
        ws.blocks.get_mut("if_blk").unwrap().mutator = MutatorState::IfMutator {
            else_if_count: 1,
            has_else: true,
        };
        link_next(&mut ws, "set_hum", "if_blk");

        // Branch 0: temp > 30
        mk(&mut ws, "cmp0", "logic_compare", BlockCategory::Logic, BlockShapeKind::Boolean, vec![f_dd("OP", "GT")]);
        mk(&mut ws, "vt0", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "temp")]);
        mk(&mut ws, "n30", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 30.0)]);
        link_val(&mut ws, "cmp0", "A", "vt0");
        link_val(&mut ws, "cmp0", "B", "n30");
        link_val(&mut ws, "if_blk", "IF0", "cmp0");

        mk(&mut ws, "pwm90", "hw_set_pwm", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("PIN", "GPIO18")]);
        mk(&mut ws, "n90", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 90.0)]);
        link_val(&mut ws, "pwm90", "DUTY", "n90");
        mk(&mut ws, "gpio_hi0", "hw_gpio_write", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("PIN", "GPIO27"), f_dd("STATE", "HIGH")]);
        mk(&mut ws, "led0", "hw_set_led", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("LED", "STATUS_LED"), f_check("ON", true), f_colour("COLOUR", "#FF4D4F")]);
        mk(&mut ws, "tel0", "hw_send_telemetry", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_text("KEY", "temp_c")]);
        mk(&mut ws, "vt_tel", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "temp")]);
        link_val(&mut ws, "tel0", "VALUE", "vt_tel");
        mk(&mut ws, "p0", "text_print", BlockCategory::Text, BlockShapeKind::Statement, vec![]);
        mk(&mut ws, "t0", "text_literal", BlockCategory::Text, BlockShapeKind::Value, vec![f_text("TEXT", "Fan HIGH: overheat")]);
        link_val(&mut ws, "p0", "TEXT", "t0");
        link_stmt(&mut ws, "if_blk", "DO0", "pwm90");
        link_next(&mut ws, "pwm90", "gpio_hi0");
        link_next(&mut ws, "gpio_hi0", "led0");
        link_next(&mut ws, "led0", "tel0");
        link_next(&mut ws, "tel0", "p0");

        // Branch 1: temp >= 24
        mk(&mut ws, "cmp1", "logic_compare", BlockCategory::Logic, BlockShapeKind::Boolean, vec![f_dd("OP", "GTE")]);
        mk(&mut ws, "vt1", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "temp")]);
        mk(&mut ws, "n24", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 24.0)]);
        link_val(&mut ws, "cmp1", "A", "vt1");
        link_val(&mut ws, "cmp1", "B", "n24");
        link_val(&mut ws, "if_blk", "IF1", "cmp1");

        mk(&mut ws, "pwm45", "hw_set_pwm", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("PIN", "GPIO18")]);
        mk(&mut ws, "n45", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 45.0)]);
        link_val(&mut ws, "pwm45", "DUTY", "n45");
        mk(&mut ws, "gpio_hi1", "hw_gpio_write", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("PIN", "GPIO27"), f_dd("STATE", "HIGH")]);
        mk(&mut ws, "led1", "hw_set_led", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("LED", "STATUS_LED"), f_check("ON", true), f_colour("COLOUR", "#FAAD14")]);
        mk(&mut ws, "p1", "text_print", BlockCategory::Text, BlockShapeKind::Statement, vec![]);
        mk(&mut ws, "t1", "text_literal", BlockCategory::Text, BlockShapeKind::Value, vec![f_text("TEXT", "Fan MED: warm")]);
        link_val(&mut ws, "p1", "TEXT", "t1");
        link_stmt(&mut ws, "if_blk", "DO1", "pwm45");
        link_next(&mut ws, "pwm45", "gpio_hi1");
        link_next(&mut ws, "gpio_hi1", "led1");
        link_next(&mut ws, "led1", "p1");

        // Else branch
        mk(&mut ws, "pwm0", "hw_set_pwm", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("PIN", "GPIO18")]);
        mk(&mut ws, "n0", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 0.0)]);
        link_val(&mut ws, "pwm0", "DUTY", "n0");
        mk(&mut ws, "gpio_lo", "hw_gpio_write", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("PIN", "GPIO27"), f_dd("STATE", "LOW")]);
        mk(&mut ws, "led2", "hw_set_led", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_dd("LED", "STATUS_LED"), f_check("ON", false), f_colour("COLOUR", "#52C41A")]);
        mk(&mut ws, "p2", "text_print", BlockCategory::Text, BlockShapeKind::Statement, vec![]);
        mk(&mut ws, "t2", "text_literal", BlockCategory::Text, BlockShapeKind::Value, vec![f_text("TEXT", "Fan OFF: optimal")]);
        link_val(&mut ws, "p2", "TEXT", "t2");
        link_stmt(&mut ws, "if_blk", "ELSE", "pwm0");
        link_next(&mut ws, "pwm0", "gpio_lo");
        link_next(&mut ws, "gpio_lo", "led2");
        link_next(&mut ws, "led2", "p2");
        ws
    }

    fn build_function_pipeline_ws() -> BlockWorkspace {
        let mut ws = BlockWorkspace::new();
        mk(&mut ws, "def_fn", "procedures_defreturn", BlockCategory::Functions, BlockShapeKind::Hat, vec![f_text("NAME", "clamp_scale")]);
        ws.blocks.get_mut("def_fn").unwrap().mutator = MutatorState::ProcedureMutator {
            params: vec!["val".to_owned()],
        };
        ws.top_blocks.push("def_fn".to_owned());

        mk(&mut ws, "constrain", "math_constrain", BlockCategory::Math, BlockShapeKind::Value, vec![]);
        mk(&mut ws, "add5", "math_arithmetic", BlockCategory::Math, BlockShapeKind::Value, vec![f_dd("OP", "ADD")]);
        mk(&mut ws, "mul2", "math_arithmetic", BlockCategory::Math, BlockShapeKind::Value, vec![f_dd("OP", "MULTIPLY")]);
        mk(&mut ws, "v_val", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "val")]);
        mk(&mut ws, "n2", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 2.0)]);
        mk(&mut ws, "n5", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 5.0)]);
        mk(&mut ws, "lo0", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 0.0)]);
        mk(&mut ws, "hi100", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 100.0)]);
        link_val(&mut ws, "mul2", "A", "v_val");
        link_val(&mut ws, "mul2", "B", "n2");
        link_val(&mut ws, "add5", "A", "mul2");
        link_val(&mut ws, "add5", "B", "n5");
        link_val(&mut ws, "constrain", "VALUE", "add5");
        link_val(&mut ws, "constrain", "LOW", "lo0");
        link_val(&mut ws, "constrain", "HIGH", "hi100");
        link_val(&mut ws, "def_fn", "RETURN", "constrain");

        mk(&mut ws, "start", "event_when_start", BlockCategory::Events, BlockShapeKind::Hat, vec![]);
        ws.top_blocks.push("start".to_owned());
        mk(&mut ws, "set_res", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "result")]);
        mk(&mut ws, "call_fn", "procedures_callreturn", BlockCategory::Functions, BlockShapeKind::Value, vec![f_text("NAME", "clamp_scale")]);
        ws.blocks.get_mut("call_fn").unwrap().mutator = MutatorState::ProcedureMutator {
            params: vec!["val".to_owned()],
        };
        mk(&mut ws, "n18", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 18.0)]);
        link_val(&mut ws, "call_fn", "ARG0", "n18");
        link_val(&mut ws, "set_res", "VALUE", "call_fn");
        link_next(&mut ws, "start", "set_res");

        mk(&mut ws, "tel", "hw_send_telemetry", BlockCategory::Hardware, BlockShapeKind::Statement, vec![f_text("KEY", "scaled")]);
        mk(&mut ws, "res_ref1", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "result")]);
        link_val(&mut ws, "tel", "VALUE", "res_ref1");
        link_next(&mut ws, "set_res", "tel");

        mk(&mut ws, "pr", "text_print", BlockCategory::Text, BlockShapeKind::Statement, vec![]);
        mk(&mut ws, "res_ref2", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "result")]);
        link_val(&mut ws, "pr", "TEXT", "res_ref2");
        link_next(&mut ws, "tel", "pr");
        ws
    }

    #[test]
    fn fibonacci_produces_exact_sequence() {
        let ws = build_fibonacci_ws();
        let mut rt = BlocklyRuntime::new();
        let res = rt.run_all(&ws);
        assert_eq!(res.status, RuntimeStatus::Completed);
        assert_eq!(
            rt.variables.get("seq"),
            Some(&BlocklyValue::List(
                [0, 1, 1, 2, 3, 5, 8, 13]
                    .into_iter()
                    .map(|n| BlocklyValue::Number(n as f64))
                    .collect()
            ))
        );
        assert_eq!(rt.console, vec!["[0, 1, 1, 2, 3, 5, 8, 13]"]);
    }

    #[test]
    fn smart_temp_all_three_sensor_branches() {
        let ws = build_smart_temp_ws();

        let mut rt = BlocklyRuntime::new();
        rt.set_sensor("TEMP_C", 31.5);
        assert_eq!(rt.run_all(&ws).status, RuntimeStatus::Completed);
        assert_eq!(rt.hardware.gpio.get("GPIO27"), Some(&true));
        assert_eq!(rt.hardware.pwm.get("GPIO18"), Some(&90.0));
        assert_eq!(
            rt.hardware.leds.get("STATUS_LED"),
            Some(&(true, "#FF4D4F".to_owned()))
        );
        assert_eq!(rt.hardware.telemetry, vec![("temp_c".to_owned(), 31.5)]);

        rt.set_sensor("TEMP_C", 25.0);
        assert_eq!(rt.run_all(&ws).status, RuntimeStatus::Completed);
        assert_eq!(rt.hardware.gpio.get("GPIO27"), Some(&true));
        assert_eq!(rt.hardware.pwm.get("GPIO18"), Some(&45.0));
        assert_eq!(
            rt.hardware.leds.get("STATUS_LED"),
            Some(&(true, "#FAAD14".to_owned()))
        );

        rt.set_sensor("TEMP_C", 18.0);
        assert_eq!(rt.run_all(&ws).status, RuntimeStatus::Completed);
        assert_eq!(rt.hardware.gpio.get("GPIO27"), Some(&false));
        assert_eq!(rt.hardware.pwm.get("GPIO18"), Some(&0.0));
        assert_eq!(
            rt.hardware.leds.get("STATUS_LED"),
            Some(&(false, "#52C41A".to_owned()))
        );
    }

    #[test]
    fn function_pipeline_evaluates_and_scopes_params() {
        let ws = build_function_pipeline_ws();
        let mut rt = BlocklyRuntime::new();
        let res = rt.run_all(&ws);
        assert_eq!(res.status, RuntimeStatus::Completed);
        assert_eq!(rt.variables.get("result"), Some(&BlocklyValue::Number(41.0)));
        assert_eq!(rt.variables.get("val"), None, "param must be scoped out");
        assert_eq!(rt.hardware.telemetry, vec![("scaled".to_owned(), 41.0)]);
        assert_eq!(rt.console, vec!["41"]);
    }

    #[test]
    fn step_one_highlights_sequential_active_blocks() {
        let ws = build_fibonacci_ws();
        let mut rt = BlocklyRuntime::new();
        rt.load(&ws);

        let s1 = rt.step_one(&ws);
        assert_eq!(s1.status, RuntimeStatus::Running);
        assert_eq!(s1.active_block_id.as_deref(), Some("set_a"));
        assert_eq!(s1.steps_executed, 1);

        let s2 = rt.step_one(&ws);
        assert_eq!(s2.status, RuntimeStatus::Running);
        assert_eq!(s2.active_block_id.as_deref(), Some("set_b"));
        assert_eq!(s2.steps_executed, 2);

        let s3 = rt.step_one(&ws);
        assert_eq!(s3.status, RuntimeStatus::Running);
        assert_eq!(s3.active_block_id.as_deref(), Some("set_seq"));
        assert_eq!(s3.steps_executed, 3);

        let s4 = rt.step_one(&ws);
        assert_eq!(s4.status, RuntimeStatus::Running);
        assert_eq!(s4.active_block_id.as_deref(), Some("rep"));
        assert_eq!(s4.steps_executed, 4);

        let s5 = rt.step_one(&ws);
        assert_eq!(s5.status, RuntimeStatus::Running);
        assert_eq!(s5.active_block_id.as_deref(), Some("app"));
        assert_eq!(s5.steps_executed, 5);
    }

    #[test]
    fn infinite_while_loop_hits_step_limit() {
        let mut ws = BlockWorkspace::new();
        mk(&mut ws, "start", "event_when_start", BlockCategory::Events, BlockShapeKind::Hat, vec![]);
        ws.top_blocks.push("start".to_owned());
        mk(&mut ws, "w", "controls_whileUntil", BlockCategory::Loops, BlockShapeKind::Statement, vec![f_dd("MODE", "WHILE")]);
        mk(&mut ws, "tr", "logic_boolean", BlockCategory::Logic, BlockShapeKind::Boolean, vec![f_dd("BOOL", "TRUE")]);
        link_val(&mut ws, "w", "BOOL", "tr");
        link_next(&mut ws, "start", "w");

        let mut rt = BlocklyRuntime::new().with_max_steps(500);
        let res = rt.run_all(&ws);
        assert_eq!(res.status, RuntimeStatus::StepLimitReached);
        assert_eq!(res.steps_executed, 500);
        assert_eq!(res.active_block_id.as_deref(), Some("w"));
    }

    #[test]
    fn infinite_recursion_hits_step_limit() {
        let mut ws = BlockWorkspace::new();
        mk(&mut ws, "def_r", "procedures_defreturn", BlockCategory::Functions, BlockShapeKind::Hat, vec![f_text("NAME", "boom")]);
        mk(&mut ws, "call_r", "procedures_callreturn", BlockCategory::Functions, BlockShapeKind::Value, vec![f_text("NAME", "boom")]);
        link_val(&mut ws, "def_r", "RETURN", "call_r");
        ws.top_blocks.push("def_r".to_owned());

        mk(&mut ws, "start", "event_when_start", BlockCategory::Events, BlockShapeKind::Hat, vec![]);
        mk(&mut ws, "sv", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "x")]);
        mk(&mut ws, "call_top", "procedures_callreturn", BlockCategory::Functions, BlockShapeKind::Value, vec![f_text("NAME", "boom")]);
        link_val(&mut ws, "sv", "VALUE", "call_top");
        link_next(&mut ws, "start", "sv");
        ws.top_blocks.push("start".to_owned());

        let mut rt = BlocklyRuntime::new().with_max_steps(200);
        let res = rt.run_all(&ws);
        assert_eq!(res.status, RuntimeStatus::StepLimitReached);
    }

    #[test]
    fn for_foreach_break_continue_and_safe_math_and_sleep() {
        let mut ws = BlockWorkspace::new();
        mk(&mut ws, "start", "event_when_start", BlockCategory::Events, BlockShapeKind::Hat, vec![]);
        ws.top_blocks.push("start".to_owned());

        mk(&mut ws, "sum0", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "sum")]);
        mk(&mut ws, "n0", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 0.0)]);
        link_val(&mut ws, "sum0", "VALUE", "n0");
        link_next(&mut ws, "start", "sum0");

        // for i from 1 to 10 step 1: if i == 3 continue; if i == 6 break; sum += i
        mk(&mut ws, "fl", "controls_for", BlockCategory::Loops, BlockShapeKind::Statement, vec![f_var("VAR", "i")]);
        mk(&mut ws, "f1", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 1.0)]);
        mk(&mut ws, "f10", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 10.0)]);
        mk(&mut ws, "fs", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 1.0)]);
        link_val(&mut ws, "fl", "FROM", "f1");
        link_val(&mut ws, "fl", "TO", "f10");
        link_val(&mut ws, "fl", "BY", "fs");
        link_next(&mut ws, "sum0", "fl");

        mk(&mut ws, "if3", "controls_if", BlockCategory::Logic, BlockShapeKind::Statement, vec![]);
        mk(&mut ws, "c3", "logic_compare", BlockCategory::Logic, BlockShapeKind::Boolean, vec![f_dd("OP", "EQ")]);
        mk(&mut ws, "vi3", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "i")]);
        mk(&mut ws, "n3", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 3.0)]);
        link_val(&mut ws, "c3", "A", "vi3");
        link_val(&mut ws, "c3", "B", "n3");
        link_val(&mut ws, "if3", "IF0", "c3");
        mk(&mut ws, "cont", "controls_flow_statements", BlockCategory::Loops, BlockShapeKind::Terminal, vec![f_dd("FLOW", "CONTINUE")]);
        link_stmt(&mut ws, "if3", "DO0", "cont");
        link_stmt(&mut ws, "fl", "DO", "if3");

        mk(&mut ws, "if6", "controls_if", BlockCategory::Logic, BlockShapeKind::Statement, vec![]);
        mk(&mut ws, "c6", "logic_compare", BlockCategory::Logic, BlockShapeKind::Boolean, vec![f_dd("OP", "EQ")]);
        mk(&mut ws, "vi6", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "i")]);
        mk(&mut ws, "n6", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 6.0)]);
        link_val(&mut ws, "c6", "A", "vi6");
        link_val(&mut ws, "c6", "B", "n6");
        link_val(&mut ws, "if6", "IF0", "c6");
        mk(&mut ws, "brk", "controls_flow_statements", BlockCategory::Loops, BlockShapeKind::Terminal, vec![f_dd("FLOW", "BREAK")]);
        link_stmt(&mut ws, "if6", "DO0", "brk");
        link_next(&mut ws, "if3", "if6");

        mk(&mut ws, "inc", "math_change", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "sum")]);
        mk(&mut ws, "vi_add", "variables_get", BlockCategory::Variables, BlockShapeKind::Value, vec![f_var("VAR", "i")]);
        link_val(&mut ws, "inc", "DELTA", "vi_add");
        link_next(&mut ws, "if6", "inc");

        // div by zero -> 0
        mk(&mut ws, "div0", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "divz")]);
        mk(&mut ws, "dexpr", "math_arithmetic", BlockCategory::Math, BlockShapeKind::Value, vec![f_dd("OP", "DIVIDE")]);
        mk(&mut ws, "d10", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 10.0)]);
        mk(&mut ws, "dz", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 0.0)]);
        link_val(&mut ws, "dexpr", "A", "d10");
        link_val(&mut ws, "dexpr", "B", "dz");
        link_val(&mut ws, "div0", "VALUE", "dexpr");
        link_next(&mut ws, "fl", "div0");

        // sleep recorded without blocking
        mk(&mut ws, "slp", "hw_sleep_ms", BlockCategory::Hardware, BlockShapeKind::Statement, vec![]);
        mk(&mut ws, "ms", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 250.0)]);
        link_val(&mut ws, "slp", "MS", "ms");
        link_next(&mut ws, "div0", "slp");

        // deterministic random int
        mk(&mut ws, "rnd", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "r")]);
        mk(&mut ws, "re", "math_random_int", BlockCategory::Math, BlockShapeKind::Value, vec![]);
        mk(&mut ws, "r1", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 1.0)]);
        mk(&mut ws, "r10", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 10.0)]);
        link_val(&mut ws, "re", "FROM", "r1");
        link_val(&mut ws, "re", "TO", "r10");
        link_val(&mut ws, "rnd", "VALUE", "re");
        link_next(&mut ws, "slp", "rnd");

        let mut rt = BlocklyRuntime::new().with_seed(42);
        let res = rt.run_all(&ws);
        assert_eq!(res.status, RuntimeStatus::Completed);
        // 1 + 2 + 4 + 5 = 12
        assert_eq!(rt.variables.get("sum"), Some(&BlocklyValue::Number(12.0)));
        assert_eq!(rt.variables.get("divz"), Some(&BlocklyValue::Number(0.0)));
        assert_eq!(rt.console, vec!["sleep 250 ms"]);
        let r1 = rt.variables.get("r").unwrap().as_number();
        assert!((1.0..=10.0).contains(&r1));

        // Reset + re-run produces identical PRNG result.
        let res2 = rt.run_all(&ws);
        assert_eq!(res2.status, RuntimeStatus::Completed);
        assert_eq!(rt.variables.get("r").unwrap().as_number(), r1);
    }

    #[test]
    fn text_and_list_ops_and_disabled_skip() {
        let mut ws = BlockWorkspace::new();
        mk(&mut ws, "tc", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "title")]);
        mk(&mut ws, "chg", "text_changeCase", BlockCategory::Text, BlockShapeKind::Value, vec![f_dd("CASE", "TITLECASE")]);
        mk(&mut ws, "tj", "text_join", BlockCategory::Text, BlockShapeKind::Value, vec![]);
        ws.blocks.get_mut("tj").unwrap().mutator = MutatorState::TextJoinMutator { item_count: 2 };
        mk(&mut ws, "s0", "text_literal", BlockCategory::Text, BlockShapeKind::Value, vec![f_text("TEXT", "hello ")]);
        mk(&mut ws, "s1", "text_literal", BlockCategory::Text, BlockShapeKind::Value, vec![f_text("TEXT", "world")]);
        link_val(&mut ws, "tj", "ADD0", "s0");
        link_val(&mut ws, "tj", "ADD1", "s1");
        link_val(&mut ws, "chg", "TEXT", "tj");
        link_val(&mut ws, "tc", "VALUE", "chg");
        ws.top_blocks.push("tc".to_owned());

        mk(&mut ws, "skip_me", "text_print", BlockCategory::Text, BlockShapeKind::Statement, vec![]);
        ws.blocks.get_mut("skip_me").unwrap().disabled = true;
        mk(&mut ws, "sm_t", "text_literal", BlockCategory::Text, BlockShapeKind::Value, vec![f_text("TEXT", "nope")]);
        link_val(&mut ws, "skip_me", "TEXT", "sm_t");
        link_next(&mut ws, "tc", "skip_me");

        mk(&mut ws, "idx", "variables_set", BlockCategory::Variables, BlockShapeKind::Statement, vec![f_var("VAR", "picked")]);
        mk(&mut ws, "gi", "lists_getIndex", BlockCategory::Lists, BlockShapeKind::Value, vec![]);
        mk(&mut ws, "lc", "lists_create_with", BlockCategory::Lists, BlockShapeKind::Value, vec![]);
        ws.blocks.get_mut("lc").unwrap().mutator = MutatorState::ListCreateMutator { item_count: 2 };
        mk(&mut ws, "l0", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 10.0)]);
        mk(&mut ws, "l1", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 20.0)]);
        mk(&mut ws, "at9", "math_number", BlockCategory::Math, BlockShapeKind::Value, vec![f_num("NUM", 9.0)]);
        link_val(&mut ws, "lc", "ADD0", "l0");
        link_val(&mut ws, "lc", "ADD1", "l1");
        link_val(&mut ws, "gi", "VALUE", "lc");
        link_val(&mut ws, "gi", "AT", "at9");
        link_val(&mut ws, "idx", "VALUE", "gi");
        link_next(&mut ws, "skip_me", "idx");

        let mut rt = BlocklyRuntime::new();
        assert_eq!(rt.run_all(&ws).status, RuntimeStatus::Completed);
        assert_eq!(
            rt.variables.get("title"),
            Some(&BlocklyValue::Text("Hello World".to_owned()))
        );
        assert_eq!(rt.variables.get("picked"), Some(&BlocklyValue::Number(20.0)));
        assert!(rt.console.is_empty(), "disabled block must be skipped");
    }
}
