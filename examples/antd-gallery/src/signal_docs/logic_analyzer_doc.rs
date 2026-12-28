//! Documentation page for **`LogicAnalyzer`** (`signal-logic-analyzer`).

use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use antd_rune::signal::{LogicAnalyzer, LogicProtocol};
use rune::{El, col};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let sig = &s.signal;

    let main_la = LogicAnalyzer::new("la-main")
        .protocol(sig.la_protocol)
        .channel_count(sig.la_channels)
        .height(290.0)
        .on_protocol_change::<GalleryState>(|st, p: LogicProtocol, _| st.signal.la_protocol = p)
        .build(cx);

    let i2c_16 = LogicAnalyzer::new("la-16ch-i2c")
        .protocol(LogicProtocol::I2c)
        .channel_count(16)
        .show_bus_hex(true)
        .edge_snap(true)
        .height(340.0)
        .build(cx);

    let demos = vec![
        CodeBoxSpec::new(
            "la-protocol-decoder",
            if is_zh { "多协议逻辑分析仪（SPI / I2C / UART）" } else { "Multi-Protocol Logic Analyzer (SPI / I2C / UART)" },
            if is_zh {
                "纯 Rust 解码器直接在时序轨道上方渲染彩色协议气泡（SPI 字节帧 / I2C START·ADDR·ACK·DATA·STOP / UART 8N1 ASCII 帧），支持拖拽边沿吸附游标 T1/T2 测量 Δt 与等效频率 f = 1/Δt。"
            } else {
                "Pure-Rust decoders render colored protocol bubbles directly above stacked waveforms (SPI, I2C, UART 8N1) with draggable edge-snapping T1/T2 cursors reporting Δt and f = 1/Δt."
            },
            r#"LogicAnalyzer::new("la")
    .protocol(LogicProtocol::Spi)
    .channel_count(8)
    .show_bus_hex(true)
    .edge_snap(true)
    .build(cx)"#,
            col().w_full().min_w(0.0).child(main_la),
        ),
        CodeBoxSpec::new(
            "la-16ch-bus-hex",
            if is_zh { "16 通道并行总线 Hex 合并视图（I2C）" } else { "16-Channel Parallel Bus Hex View (I2C)" },
            if is_zh {
                "同时展示 16 路数字通道与可折叠 BUS Hex 合并轨道，支持滚轮缩放与拖拽平移。"
            } else {
                "Displays 16 stacked digital tracks with a collapsible parallel Hex bus track, wheel zoom, and drag pan."
            },
            r#"LogicAnalyzer::new("la16")
    .protocol(LogicProtocol::I2c)
    .channel_count(16)
    .show_bus_hex(true)
    .build(cx)"#,
            col().w_full().min_w(0.0).child(i2c_16),
        ),
    ];

    let api = vec![
        ApiRow::new("protocol", if is_zh { "内置 SPI / I2C / UART 解码器" } else { "Built-in protocol decoder" }, "LogicProtocol", "Spi"),
        ApiRow::new("channel_count", if is_zh { "8 或 16 通道时序轨道" } else { "8 or 16 tracks" }, "usize", "8"),
        ApiRow::new("show_bus_hex", if is_zh { "显示/折叠 Hex 并行总线" } else { "Show collapsible Hex bus" }, "bool", "true"),
        ApiRow::new("edge_snap", if is_zh { "T1/T2 游标自动吸附最近跳变沿" } else { "Edge-snapping cursors" }, "bool", "true"),
        ApiRow::new("decode_spi / decode_i2c / decode_uart", if is_zh { "纯 Rust 协议解析函数" } else { "Pure-Rust decoder fns" }, "fn", "-"),
    ];
    let tokens = vec![
        TokenRow::new("BubbleKind", if is_zh { "Start/Stop/Addr/Data/Ack/Nack 语义着色" } else { "Semantic bubble colors" }, "enum", "-"),
        TokenRow::new("snap_to_nearest_edge", if is_zh { "跳变沿精确吸附辅助函数" } else { "Edge snap helper" }, "fn", "radius=6"),
    ];

    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
