# Spec Delta

## Purpose

提供类似 macOS Finder / iTunes 专辑画廊的封面网格行内详情展开视图，点击任意封面项时在其所在行正下方平滑推开全宽详情面板并以滑行箭头指示当前选中卡片。

## ADDED Requirements

### Requirement: Inline full-width row detail disclosure below active grid row
封面视图组件 MUST 根据当前可用容器宽度与设定列数（或自适应项宽）将封面卡片按行排布；当某张卡片被激活时，仅在该卡片所属网格行的正下方以固定拓扑平滑展开全宽详情插槽面板，并在再次点击同一卡片或按 `Escape` 时平滑折叠收起。

#### Scenario: Clicking a cover card expands detail drawer directly under its row
- **WHEN** 8 张封面卡片按每行 4 列排成两行且用户点击第 1 行第 2 张卡片
- **THEN** 全宽详情面板精确插入在第 1 行与第 2 行之间平滑展开，第 2 行卡片整体顺滑下移而不弹出遮挡视线的模态浮层

### Requirement: Sliding pointer arrow and keyboard grid navigation
展开的行内详情面板顶部边缘 MUST 渲染指向当前激活卡片水平中心的指示三角箭头；当用户点击同一行内另一张卡片或通过方向键切换同行选中项时，面板保持展开高度不变而顶部箭头零过冲平滑横移对齐新卡片中心。

#### Scenario: Switching selection within the same row glides pointer arrow horizontally
- **WHEN** 第 1 行第 2 张卡片处于展开态时用户点击或按 `ArrowRight` 切换到第 1 行第 3 张卡片
- **THEN** 第 1 行下方的详情区直接刷新为第 3 张卡片的内容且保持展开不闪烁，顶部指向箭头平滑滑行至第 3 张卡片中心下方