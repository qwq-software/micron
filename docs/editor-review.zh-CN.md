# Micron 编辑器对比与验收

对照 [OpenPencil f7969ee](https://github.com/open-pencil/open-pencil/tree/f7969eede81ac43ea1116a9d0f0e58c824e85fbb) 和本地两个 Micron 工作区。比较范围为桌面编辑器、文档模型和交付流程。表中仅第一、二项是本轮新增。

| 工作流 | OpenPencil 的做法 | Micron 的取舍 |
| --- | --- | --- |
| 交付前检查 | [规则预设](https://github.com/open-pencil/open-pencil/blob/f7969eede81ac43ea1116a9d0f0e58c824e85fbb/packages/core/src/lint/presets.ts)把检查选项和严重程度放在一起，团队可区分建议和错误 | 本轮新增三档阈值和逐项开关。保留原默认值，具体尺寸直接显示。尚无团队共享预设或严重程度配置。 |
| 变量使用 | [硬编码颜色规则](https://github.com/open-pencil/open-pencil/blob/f7969eede81ac43ea1116a9d0f0e58c824e85fbb/packages/core/src/lint/rules/no-hardcoded-colors.ts)从变量表寻找可替代颜色 | 本轮把填充、排版、间距等未绑定值列出来，即使尚未建变量也能盘点。匹配预览只列有候选的属性。按原有模式和别名解析，用户确认后绑定。 |
| 画布编辑 | [布局间距](https://github.com/open-pencil/open-pencil/blob/f7969eede81ac43ea1116a9d0f0e58c824e85fbb/packages/core/src/layout/spacing-marks.ts)把几何计算和叠层显示分开 | Micron 已将所有可见间距的区域和手柄中心合并计算。保留 Rust 布局和原生绘制。后续应为大画框增加不同缩放级别的截图回归。 |
| 原型体验 | [组件行为](https://github.com/open-pencil/open-pencil/blob/f7969eede81ac43ea1116a9d0f0e58c824e85fbb/packages/docs/development/behaviours-and-preview.md)把变体和插槽绑定到真实控件，能预览键盘焦点、输入和状态 | Micron 已支持事件、条件、变量赋值和跳转。建议下一步先给开关和选项卡定义值、状态、焦点顺序，接到原生预览。验证键盘操作和退出预览后设计稿保持不变。 |
| 文件迁移 | [Sketch 读取](https://github.com/open-pencil/open-pencil/blob/f7969eede81ac43ea1116a9d0f0e58c824e85fbb/packages/core/src/io/formats/sketch/read.ts)提供了额外的格式入口 | Micron 当前以 micron-fig 为主。扩展 Sketch 时先测页面、符号实例和文本，再评估蒙版与复杂效果。缺失特性应给出图层清单。 |
| 开发交付 | [JSX 行为导出](https://github.com/open-pencil/open-pencil/tree/f7969eede81ac43ea1116a9d0f0e58c824e85fbb/packages/design-jsx/src/behaviours)能带出控件语义 | Micron 的 React 样式导出可继续复用。完整控件导出应和原型共用属性映射，避免预览状态与导出代码不一致。 |

## 双端测试路径

打开「设计检查」，点搜索框右侧的调节图标。配置只在本次面板中有效，重置可恢复原有 12 项检查。以下是产品检查阈值，不能代替无障碍合规测试。

| 档位 | 最小字号 | 最小点击区域边长 | 最大嵌套层级 |
| --- | ---: | ---: | ---: |
| 紧凑 | 11 px | 24 px | 10 |
| 默认 | 12 px | 44 px | 8 |
| 严格 | 14 px | 48 px | 6 |

1. 新建两个 12 px 纯文本图层，命名为 Title 和 Caption。切换到严格，搜索 caption。复制报告时小字号组只应包含 Caption。
2. 点「预览修改」，只勾选 Caption 的字号项。应用后应为 14 px，撤销后回到 12 px。锁定或绑定字号变量后不应再提供这个修改。
3. 为两个矩形设置相同圆角，创建同值的圆角变量。进入「变量」，点「检查变量绑定」，搜索其中一个图层名。匹配、确认、撤销时只应影响该图层的相应属性。
4. 企业端在只读状态检查报告，验证没有写入入口。预览后如果协作者改了候选值，应重新检查后再提交。
