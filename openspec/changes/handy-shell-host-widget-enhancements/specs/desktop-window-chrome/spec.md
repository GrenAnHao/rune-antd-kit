# Spec Delta

## ADDED Requirements

### Requirement: Active and inactive window outer glow border and translucent backdrop mode
窗口框架组件 SHALL 支持配置激活态与非激活态双态外辉光边框色（对标 Visual Studio `GlowWindow`），在窗口聚焦与失焦切换时平滑过渡边框及外扩散辉光色彩；同时 SHALL 支持半透明背景磨砂透传材质模式（对标 `BlurWindow`），以便与桌面底层透明合成画布协同。

#### Scenario: WindowFrame transitions outer glow color when window focus changes
- **WHEN** 配置了主色激活辉光与中性灰失焦辉光的窗口框架从 `focused = true` 切换为 `focused = false`
- **THEN** 窗口外框线与柔和外扩散阴影色平滑切换为非激活辉光色，且静止后保持 0-FPS 待机