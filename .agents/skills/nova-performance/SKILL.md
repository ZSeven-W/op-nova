---
name: nova-performance
description: Profile and optimize OP Nova and Jian UI game rendering, recording, GPU readback, animation and memory. Use for low FPS, camera-cut stutter, high CPU or memory, and same-quality performance comparisons against Godot or a prior build. Includes paired frame-time validation.
---

# Nova 性能优化

先确认用户关心的是实际游玩、编辑器交互、纯 3D 回放，还是录制吞吐量。只在相同的计时范围内比较。用户要求更快时，保留失败结果和质量约束，找到真实瓶颈再改。

## 先建可复现的基线

1. 确认代码所在的仓库和实际运行的二进制。分别记下版本、编译配置、设备、渲染后端和项目副本。检查本地修改。实验工程内的修复需要在目标工程独立编译和验收。
2. 固定随机种子、输入、相机、骨骼姿态和事件时钟。对齐模型、三角形、贴图、LOD、视距、内部渲染尺寸、灯光、阴影、抗锯齿和后处理。比对提交对象和可见效果，允许引擎采用自己的剔除和缓存策略。
3. 实玩测量包括游戏逻辑。渲染对照可以让双方读取相同的变换轨迹，明确列出排除项。若一侧在执行完整逻辑、另一侧只播动画，拆分报告，不据此声称某引擎更快。
4. 在同一台设备以优化构建交替串行运行。相同预热后，保留全部有效帧，包括切镜、首次出现的新资产和战斗高峰。需要评估冷启动时另测首次载入。重复多轮并保留每轮原始数据。
5. 分开统计模拟、资源加载、提交、GPU 完成与读回、编码和写盘。计时结束前等最后一个结果可读取，异步流水线计入排空时间。不要用 MP4 的名义帧率作为实测 FPS。

## 一次解决一个瓶颈

按帧耗时峰值定位场景，参考 [Nova 与 Jian 排查清单](references/rendering.md)。优先消除重复计算、重复上传和无效复制。改动后重跑同一批帧。遇到视觉变化、报错、资源泄漏或尾延迟回退，先定位原因再接受该优化。

- 验证着色器、读回、完整播放和交互路径。空画面、无效 GPU pipeline、重复旧帧或尺寸错误会让统计失真。发现这些情况时隔离该轮结果，修复后重跑。
- 用同一时间点的无损画面对照。检查运动时的骨骼、遮挡、阴影、材质、粒子和 HUD。SSIM 只辅助定位差异。不要在未经允许时降低任一侧的效果、画质或逻辑复杂度。
- 补上回归测试，再用真正的主工程构建、渲染和读回。只有已确认的远端结果才计作 CI 通过。上传、公开素材或发布版本需要相应授权。

## 汇总与交付

使用 [compare.py](scripts/compare.py) 校验每轮 CSV。每个文件代表一轮，至少包含唯一的 `frame` 和正数 `total_us`。同名 JSON 可提供 `cpu`、`seconds_sampled`、`footprint`、`rss`，内存单位为 MiB。可选同名日志中发现 GPU 错误或零校验值会终止汇总。程序不代替画面验收。

```sh
python3 .agents/skills/nova-performance/scripts/compare.py \
  --before baseline/round-*.csv --after candidate/round-*.csv
```

按总帧数除以累计耗时报告平均 FPS。1% Low 使用最慢 1% 帧的平均耗时换算。列出 P95 帧时、进程 CPU、物理内存峰值和 RSS，注明采样间隔及单核 100% 的口径。不同内存口径分列。报告改善幅度、回退、轮间波动、画面对照、修改位置和可重复执行的命令。只将结论用于实测设备、版本与负载。
