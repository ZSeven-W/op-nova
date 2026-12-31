# 移动矩形场景的离屏吞吐测试

这项测试回答一个很窄的问题。脚本每帧重新提交 1,024 个移动矩形，等 GPU 把整帧画完并读回 CPU 内存，需要多久？

测试从玩家输入经过脚本和绘制接口，一直到取得 1280 × 720 像素。关闭垂直同步，不计窗口展示、输入延迟、编辑器工具栏、声音和 PNG 编码。这是离屏处理能力，不能外推到显示器帧率、任意 3D 游戏或整个引擎。

## 可比条件

- Apple M2 Pro，32 GB，macOS 26.6.2，Rust 1.100.1，Nova 使用 release 测试构建。Jian UI 为 [0d887ae](https://github.com/ZSeven-W/jian/commit/0d887aea6a41c54d9dea75f6bbfefb645ee7305c)，OP Studio 为 [456ed49](https://github.com/ZSeven-W/op-studio/commit/456ed49d7e546b703b237108d92f206356b6547c)。
- Godot 4.7.2 stable 官方 macOS 程序，Metal Forward+，禁用 3D，通过 GDScript 向单个 RenderingServer 画布项提交矩形。每帧调用 `force_draw(false)` 后读取根视口。Nova 在桌面 F5 所用的 QuickJS 和 Canvas 上运行，使用 Jian 的离屏窗口。两边都是 Metal 和 4× MSAA。进程形态和框架常驻开销不同，不能把内存差值全部归因于绘制代码。
- [JavaScript](field.js) 和 [GDScript](godot/field.gd) 按相同帧号、整数坐标、尺寸、颜色和顺序绘制。每帧一块不透明背景，四组各 256 个不透明矩形。这个场景有利于连续同色批处理，不包含纹理、文字、物理或大量材质切换。
- 每轮每个进程预热 60 帧。交替顺序为「旧 Nova、新 Nova、Godot」「新 Nova、Godot、旧 Nova」「Godot、旧 Nova、新 Nova」。保留慢轮。每轮在第 0 帧、中间帧、最后一帧保存截图，逐字节比对 RGB，且要求这三个时刻的画面彼此不同。没有验证其他时刻或 Alpha 通道。
- 旧 Nova 为 [7a7b5ae](https://github.com/ZSeven-W/op-nova/commit/7a7b5ae8710f83b0b98eda89c12f01a817db810e) 加测试驱动。旧接口没有采样数查询，用原本 4× 配置，基线仅作项目内回归参照。新构建和 Godot 都断言采样数。
- FPS 按总帧数除以累计用时。P95 是帧时第 95 百分位。1% Low 用最慢 1% 帧的平均耗时换算。macOS 每约 10 ms 采样各进程的用户态和内核态 CPU 时间、物理占用和 RSS。CPU 按采样窗口加权，100% 表示单核占满。物理占用与 RSS 取观测峰值，二者不能相加。数字不包括系统驱动和其他进程的全部开销。

## 短测

每轮每个程序 1,200 帧，共 3,600 帧。三次运行的样本帧 RGB 一致。

| 构建 | 三轮 FPS | 总 FPS | 1% Low | P95 毫秒 | CPU | 物理峰值 MiB | RSS 峰值 MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Nova 旧版 | 340 / 301 / 306 | 314.7 | 154.8 | 4.389 | 53.95% | 78.0 | 48.0 |
| Godot | 506 / 514 / 536 | 518.0 | 310.2 | 2.720 | 62.24% | 228.0 | 323.5 |
| Nova 新版 | 827 / 1,103 / 1,127 | 998.5 | 279.1 | 1.396 | 57.48% | 76.9 | 45.1 |

新版的平均吞吐是 Godot 的 1.93 倍。短测的 1% Low 低了约 10%。第一轮有 49 帧超过 2 毫秒，最长 5.032 毫秒，其中 4.651 毫秒在绘制和读回阶段。后两轮分别有 2 和 2 帧超过 2 毫秒。与旧版相比，新版在不限速下 CPU 占用增加 3.53 个百分点，平均每帧 CPU 时间估计从 1.71 降到 0.58 毫秒。

## 改动

Nova 把同色且相邻的矩形放进有界的浮点缓冲，保留透明层顺序。上一帧的绘制列表和坐标在下一帧校验完后才替换。Jian 批量提交矩形，合并符合条件的背景清屏和绘制，离屏渲染与拷贝共用一次提交。Metal 在映射完成前最多短等待八次，超过后阻塞等待对应提交，不会提前读取缓冲。

## 延长采样

没有修改二进制，保持相同预热和三轮次序，把每轮改为 4,800 帧。每个程序累计 14,400 帧。中间帧改为第 2,400 帧，末帧为第 4,799 帧。所有抽样的 RGB 仍一致。

| 构建 | 三轮 FPS | 总 FPS | 1% Low | P95 毫秒 | CPU | 物理峰值 MiB | RSS 峰值 MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Nova 旧版 | 328 / 306 / 303 | 311.8 | 163.3 | 4.441 | 53.62% | 78.6 | 48.0 |
| Godot | 528 / 538 / 535 | 533.5 | 296.6 | 2.526 | 61.47% | 244.0 | 340.6 |
| Nova 新版 | 1,047 / 1,031 / 1,004 | 1,027.4 | 343.9 | 1.391 | 58.83% | 75.6 | 45.6 |

| 平均每帧 | 脚本更新和指令准备 | 绘制及同步读回 | 估算进程 CPU 时间 |
| --- | ---: | ---: | ---: |
| Nova 旧版 | 1.347 ms | 1.860 ms | 1.720 ms |
| Godot | 0.186 ms | 1.688 ms | 1.152 ms |
| Nova 新版 | 0.355 ms | 0.618 ms | 0.573 ms |

长测中，Nova 新版吞吐约为 Godot 的 1.93 倍，P95 帧时低约 45%，1% Low 高约 16%。脚本与指令准备依然比 Godot 多用约 0.17 毫秒。主要优势来自绘制和同步读回。两边指令在哪个阶段提交并不完全相同，阶段拆分仅用于定位。短测的慢帧没有被排除，长测也不能证明这些波动已经消失。Godot 的物理内存峰值第一轮为 244 MiB，后两轮约 168 MiB。以上为单机数据，不能代表其他 GPU 或持续高负载时的结果。

下一项可验证的工作是减少脚本指令准备时间，并在有纹理、透明叠加、动画和真实窗口展示的场景重新采样。[两组汇总、二进制和 RGB 哈希](results.json)可用于核对。

## 本机复测

在仓库根目录运行。准备 Apple 芯片 Mac、Rust、Python 3、ffmpeg 和带 Metal 的 Godot。设置 `GODOT` 指向本机可执行文件。输出目录必须尚不存在。建议先结束其他构建，保持供电和显示配置不变。

```sh
NOVA=$(benchmarks/field/build.sh)
python3 benchmarks/field/measure.py --nova "$NOVA" --godot "$GODOT" \
  --frames 4800 --rounds 3 --output out/field-long
python3 .agents/skills/nova-performance/scripts/compare.py \
  --before out/field-long/godot-*.csv --after out/field-long/nova-*.csv
```

短测将 `--frames` 改为 1200 并使用另一个输出目录。仅传两个程序时依次交替先后。若需三方对比，传 `--base` 指定旧版测试程序。可在单独的旧版工作树中复制本目录和 `src/field_bench.rs`，在 `src/program_ui.rs` 末尾增加 `#[cfg(test)] #[path="field_bench.rs"] mod field_bench;`。旧驱动不设置 `packed`、`parameters` 两个新字段，且移除采样数断言与后端打印，再运行旧版工作树内的构建脚本。不要拿不同分辨率、抗锯齿、场景内容或显示模式的数据一起比较。

输出包含每帧 CSV、进程采样、时钟窗口、各轮摘要、运行日志、PNG 和 RGB 哈希。测试驱动在 [src/field_bench.rs](../../src/field_bench.rs)，采样和校验逻辑在 [measure.py](measure.py)。

## 比较两套 Nova 或 Jian UI 构建

用两个独立目标目录编译同一份 Nova 测试程序。先记录每边的 Nova 提交和 `.deps/op/.ready`，再把两个可执行文件的绝对路径分别放入 `BASE` 和 `NOVA`。只比较依赖时，应固定 Nova 源码、工作负载和其他依赖。macOS 上的命令如下。

```sh
python3 benchmarks/field/measure.py --base "$BASE" --nova "$NOVA" --frames 2400 --rounds 4 --output out/field-pair
python3 .agents/skills/nova-performance/scripts/compare.py --before out/field-pair/base-*.csv --after out/field-pair/nova-*.csv
```

每一轮调换运行顺序。每次先预热 60 帧，再记录全部帧的时间和进程用量。脚本分别确认两边使用 Metal 和 4× MSAA，并要求首帧、中间帧、末帧三组 RGB 数据在所有轮次中一致。该对比只运行 Nova 无头测试程序。保留 `--godot` 参数可按上文加入 Godot。
